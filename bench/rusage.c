// Run a command and report its own peak RSS and wall time.
// The wrapper is a small static-ish C binary so its pre-exec footprint (which
// floors ru_maxrss) is a couple of hundred KB rather than Python's 10 MB.
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <sys/resource.h>
#include <time.h>
#include <unistd.h>
#include <fcntl.h>
#include <spawn.h>

extern char **environ;

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: rusage CMD [ARGS...]\n"); return 2; }
    posix_spawn_file_actions_t fa;
    posix_spawn_file_actions_init(&fa);
    posix_spawn_file_actions_addopen(&fa, 1, "/dev/null", O_WRONLY, 0);
    posix_spawn_file_actions_addopen(&fa, 2, "/dev/null", O_WRONLY, 0);
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    pid_t pid;
    int rc = posix_spawn(&pid, argv[1], &fa, NULL, argv + 1, environ);
    if (rc != 0) { fprintf(stderr, "spawn failed: %d\n", rc); return 3; }
    int status;
    struct rusage ru;
    wait4(pid, &status, 0, &ru);
    clock_gettime(CLOCK_MONOTONIC, &t1);
    double ms = (t1.tv_sec - t0.tv_sec) * 1000.0 + (t1.tv_nsec - t0.tv_nsec) / 1e6;
    printf("%ld %.3f %d\n", ru.ru_maxrss, ms, WIFEXITED(status) ? WEXITSTATUS(status) : -1);
    return 0;
}
