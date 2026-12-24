/* Test shim (LD_PRELOAD, mr-sitting only): once the file named by SHIM_ARM
 * exists, the next thread the program starts finds its first stack mapping
 * made from inside it (std's signal stack) refused with EAGAIN, as at the
 * memory-lock limit. Each step is logged to SHIM_LOG. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static __thread int fail_next;
static int fired;

static void note(const char *s) {
    const char *p = getenv("SHIM_LOG");
    if (!p) return;
    int fd = open(p, O_WRONLY | O_APPEND | O_CREAT, 0600);
    if (fd < 0) return;
    if (write(fd, s, strlen(s)) < 0) {}
    close(fd);
}

struct wrap { void *(*f)(void *); void *a; };

static void *tramp(void *p) {
    struct wrap w = *(struct wrap *)p;
    free(p);
    fail_next = 1;
    return w.f(w.a);
}

int pthread_create(pthread_t *t, const pthread_attr_t *attr,
                   void *(*f)(void *), void *a) {
    int (*real)(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *) =
        dlsym(RTLD_NEXT, "pthread_create");
    const char *arm = getenv("SHIM_ARM");
    char exe[512];
    ssize_t n = readlink("/proc/self/exe", exe, sizeof exe - 1);
    exe[n > 0 ? n : 0] = 0;
    if (arm && !fired && strstr(exe, "mr-sitting") && access(arm, F_OK) == 0) {
        fired = 1;
        struct wrap *w = malloc(sizeof *w);
        w->f = f;
        w->a = a;
        note("armed\n");
        return real(t, attr, tramp, w);
    }
    return real(t, attr, f, a);
}

void *mmap64(void *addr, size_t len, int prot, int flags, int fd, off64_t off) {
    void *(*real)(void *, size_t, int, int, int, off64_t) = dlsym(RTLD_NEXT, "mmap64");
    if (fail_next && (flags & MAP_STACK)) {
        fail_next = 0;
        note("refused\n");
        errno = EAGAIN;
        return MAP_FAILED;
    }
    return real(addr, len, prot, flags, fd, off);
}

void *mmap(void *addr, size_t len, int prot, int flags, int fd, off_t off) {
    return mmap64(addr, len, prot, flags, fd, off);
}
