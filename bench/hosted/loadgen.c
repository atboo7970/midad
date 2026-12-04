// loadgen: N keep-alive connections (one thread each) hammer one GET path for
// a fixed number of seconds. Counts complete 200 responses and errors.
// usage: loadgen PORT PATH CONNS SECONDS
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static int port;
static const char *path;
static double deadline;
static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec / 1e9;
}
struct st { long ok, err; double lat; };

typedef struct { int fd; char buf[1 << 16]; int len, pos; } rd;
static int fill(rd *r) {
    if (r->pos < r->len) return 1;
    int n = recv(r->fd, r->buf, sizeof r->buf, 0);
    if (n <= 0) return 0;
    r->len = n; r->pos = 0;
    return 1;
}
static int getc_(rd *r) { if (!fill(r)) return -1; return (unsigned char)r->buf[r->pos++]; }
static int line(rd *r, char *out, int max) {
    int n = 0, c;
    while ((c = getc_(r)) >= 0) {
        if (c == '\n') { if (n && out[n - 1] == '\r') n--; out[n] = 0; return n; }
        if (n < max - 1) out[n++] = (char)c;
    }
    return -1;
}
static int skip(rd *r, long n) {
    while (n > 0) {
        if (!fill(r)) return 0;
        long avail = r->len - r->pos;
        long k = avail < n ? avail : n;
        r->pos += (int)k; n -= k;
    }
    return 1;
}
static int connect_(void) {
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in a = {0};
    a.sin_family = AF_INET; a.sin_port = htons(port);
    inet_pton(AF_INET, "127.0.0.1", &a.sin_addr);
    if (connect(fd, (struct sockaddr *)&a, sizeof a) < 0) { close(fd); return -1; }
    int one = 1; setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    return fd;
}
// one request/response; 1 = complete 200, 0 = error
static int once(rd *r, const char *req, int reqlen) {
    if (send(r->fd, req, reqlen, MSG_NOSIGNAL) != reqlen) return 0;
    char l[4096];
    if (line(r, l, sizeof l) < 0) return 0;
    int ok = strncmp(l, "HTTP/1.1 200", 12) == 0;
    long cl = -1; int chunked = 0;
    for (;;) {
        int n = line(r, l, sizeof l);
        if (n < 0) return 0;
        if (n == 0) break;
        if (!strncasecmp(l, "content-length:", 15)) cl = atol(l + 15);
        if (!strncasecmp(l, "transfer-encoding:", 18) && strcasestr(l, "chunked")) chunked = 1;
    }
    if (chunked) {
        for (;;) {
            if (line(r, l, sizeof l) < 0) return 0;
            long sz = strtol(l, NULL, 16);
            if (sz == 0) { line(r, l, sizeof l); break; }
            if (!skip(r, sz)) return 0;
            if (line(r, l, sizeof l) < 0) return 0;
        }
    } else if (cl >= 0) {
        if (!skip(r, cl)) return 0;
    } else return 0;
    return ok;
}
static void *worker(void *arg) {
    struct st *s = arg;
    char req[512];
    int reqlen = snprintf(req, sizeof req, "GET %s HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: */*\r\n\r\n", path);
    rd *r = calloc(1, sizeof *r);
    r->fd = -1;
    while (now() < deadline) {
        if (r->fd < 0) {
            r->fd = connect_(); r->len = r->pos = 0;
            if (r->fd < 0) { s->err++; usleep(1000); continue; }
        }
        double t0 = now();
        if (once(r, req, reqlen)) { s->ok++; s->lat += now() - t0; }
        else { s->err++; close(r->fd); r->fd = -1; }
    }
    if (r->fd >= 0) close(r->fd);
    free(r);
    return NULL;
}
int main(int argc, char **argv) {
    if (argc < 5) { fprintf(stderr, "usage: loadgen PORT PATH CONNS SECONDS\n"); return 2; }
    port = atoi(argv[1]); path = argv[2];
    int conns = atoi(argv[3]); double secs = atof(argv[4]);
    pthread_t *th = calloc(conns, sizeof *th);
    struct st *st = calloc(conns, sizeof *st);
    double t0 = now(); deadline = t0 + secs;
    for (int i = 0; i < conns; i++) pthread_create(&th[i], NULL, worker, &st[i]);
    long ok = 0, err = 0; double lat = 0;
    for (int i = 0; i < conns; i++) { pthread_join(th[i], NULL); ok += st[i].ok; err += st[i].err; lat += st[i].lat; }
    double el = now() - t0;
    printf("requests=%ld errors=%ld rps=%.0f mean_latency_us=%.0f\n", ok, err, ok / el, ok ? lat / ok * 1e6 : 0.0);
    return 0;
}
