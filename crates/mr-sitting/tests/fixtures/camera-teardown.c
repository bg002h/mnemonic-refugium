/* Triage mrc-4: a failed munmap must not free the tracking struct; a retry must reach the map. */
#include <assert.h>
#include <errno.h>
#include <stdarg.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/ioctl.h>
#include <poll.h>
#define ioctl fake_ioctl
#define mmap fake_mmap
#define munmap fake_munmap
#define poll fake_poll
void fake_free(void *);
int fake_ioctl(int, unsigned long, ...);
void *fake_mmap(void *, size_t, int, int, int, off_t);
int fake_munmap(void *, size_t);
int fake_poll(struct pollfd *, nfds_t, int);
#define free(p) fake_free(p)
#include "../../src/camera.c"
#undef free

static unsigned char pixels[16], pixels2[16];
static int munmap_fails = 1, munmap_calls, freed;
static void *tracked;
/* Second scenario: two maps; map 1 fails to unmap on the first call only. */
static int two_maps, mapped, streamoffs, fail_map1, unmaps_of[2];

int fake_ioctl(int fd, unsigned long op, ...) {
    va_list args;
    va_start(args, op);
    void *arg = va_arg(args, void *);
    va_end(args);
    if (op == VIDIOC_REQBUFS) ((struct v4l2_requestbuffers *)arg)->count = two_maps ? 2 : 1;
    if (op == VIDIOC_STREAMOFF) ++streamoffs;
    if (op == VIDIOC_QUERYBUF) ((struct v4l2_buffer *)arg)->length = sizeof pixels;
    return 0;
}
void *fake_mmap(void *a, size_t n, int p, int f, int fd, off_t o) {
    return two_maps && mapped++ ? pixels2 : pixels;
}
int fake_munmap(void *a, size_t n) {
    ++munmap_calls;
    if (two_maps) {
        int i = a == pixels2;
        ++unmaps_of[i];
        if (i && fail_map1) { fail_map1 = 0; errno = EIO; return -1; }
        return 0;
    }
    if (munmap_fails) { errno = EIO; return -1; }
    return 0;
}
int fake_poll(struct pollfd *f, nfds_t c, int t) { return 0; }
void fake_free(void *p) { if (p == tracked) ++freed; (free)(p); }

int main(void) {
    struct camera_stream *s = sitting_camera_start(1);
    assert(s);
    tracked = s;
    assert(sitting_camera_stop(s) < 0 && munmap_calls == 1);
    /* The map is still live, so its tracking struct must still be reachable. */
    assert(freed == 0);
    munmap_fails = 0;
    assert(sitting_camera_stop(s) == 0 && munmap_calls == 2 && freed == 1);
    /* A retry repeats only the steps that failed: STREAMOFF and map 0 once, map 1 twice. */
    two_maps = 1;
    fail_map1 = 1;
    streamoffs = 0;
    s = sitting_camera_start(1);
    assert(s);
    tracked = s;
    freed = 0;
    assert(sitting_camera_stop(s) < 0 && unmaps_of[0] == 1 && unmaps_of[1] == 1 && freed == 0);
    assert(sitting_camera_stop(s) == 0 && freed == 1);
    assert(streamoffs == 1 && unmaps_of[0] == 1 && unmaps_of[1] == 2);
    return 0;
}
