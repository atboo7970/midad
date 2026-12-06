#define _GNU_SOURCE
// A keep-alive load client for bench/memory/run.sh: one connection, one
// request at a time, so the server's memory is measured without a connection
// pool or pipelining standing in the way. Prints the number of complete
// responses it read, which is the divisor for bytes-per-request.
//
//   load HOST PORT PATH REQUESTS SECONDS
//
// Stops at REQUESTS complete responses or at SECONDS, whichever comes first.
#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static double now_s(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
}

// Reads one response: headers up to a blank line, then Content-Length bytes.
// Returns 1 on a complete response, 0 on a short read (server closed).
static int read_response(int fd, char *buf, size_t cap) {
    size_t have = 0;
    char *end = NULL;
    for (;;) {
        if (have == cap) return 0;
        ssize_t n = recv(fd, buf + have, cap - have, 0);
        if (n <= 0) return 0;
        have += (size_t)n;
        buf[have] = 0;
        end = strstr(buf, "\r\n\r\n");
        if (end) break;
    }
    long body = 0;
    const char *cl = strcasestr(buf, "\r\nContent-Length:");
    if (!cl) return 0;
    body = strtol(cl + strlen("\r\nContent-Length:"), NULL, 10);
    size_t head_len = (size_t)(end - buf) + 4;
    size_t got = have - head_len;
    while ((long)got < body) {
        size_t room = cap - have;
        if (room == 0) return 0;
        ssize_t n = recv(fd, buf + have, room, 0);
        if (n <= 0) return 0;
        have += (size_t)n;
        got += (size_t)n;
    }
    return 1;
}

int main(int argc, char **argv) {
    if (argc != 6) {
        fprintf(stderr, "usage: load HOST PORT PATH REQUESTS SECONDS\n");
        return 2;
    }
    const char *host = argv[1];
    int port = atoi(argv[2]);
    const char *path = argv[3];
    long want = atol(argv[4]);
    double limit = atof(argv[5]);

    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) { perror("socket"); return 3; }
    struct sockaddr_in a;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons((unsigned short)port);
    if (inet_pton(AF_INET, host, &a.sin_addr) != 1) { fprintf(stderr, "bad host %s\n", host); return 3; }
    if (connect(fd, (struct sockaddr *)&a, sizeof a) != 0) { perror("connect"); return 3; }
    int one = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);

    char req[512];
    int req_len = snprintf(req, sizeof req,
                           "GET %s HTTP/1.1\r\nHost: %s:%d\r\nConnection: keep-alive\r\n\r\n",
                           path, host, port);
    static char buf[1 << 16];
    double t0 = now_s();
    long done = 0;
    while (done < want && now_s() - t0 < limit) {
        size_t sent = 0;
        while (sent < (size_t)req_len) {
            ssize_t n = send(fd, req + sent, (size_t)req_len - sent, 0);
            if (n <= 0) { fprintf(stderr, "send failed after %ld\n", done); goto out; }
            sent += (size_t)n;
        }
        if (!read_response(fd, buf, sizeof buf - 1)) {
            fprintf(stderr, "short read after %ld\n", done);
            goto out;
        }
        done++;
    }
out:
    printf("%ld\n", done);
    close(fd);
    return 0;
}
