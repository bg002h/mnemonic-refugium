/* Exercise startup, preview and cleanup with a V4L2 device double. */
#include <assert.h>
#include <errno.h>
#include <stdarg.h>
#define ioctl fake_ioctl
#define mmap fake_mmap
#define munmap fake_munmap
#define poll fake_poll
#include "../../src/camera.c"

static unsigned char pixels[16];
static int poll_result = 1, poll_events = POLLIN, bad, empty;
static int fail_start, fail_queue, stops, releases, dequeued;
static int queued;

int fake_ioctl(int fd, unsigned long op, ...) {
    va_list args;
    va_start(args, op);
    void *arg = va_arg(args, void *);
    va_end(args);
    if (op == VIDIOC_REQBUFS)
        ((struct v4l2_requestbuffers *)arg)->count = 1;
    if (op == VIDIOC_QUERYBUF)
        ((struct v4l2_buffer *)arg)->length = sizeof pixels;
    if (op == VIDIOC_QBUF) ++queued;
    if (op == VIDIOC_DQBUF) {
        struct v4l2_buffer *buf = arg;
        ++dequeued;
        buf->bytesused = (dequeued == 1 || empty) ? 0 : sizeof pixels;
        if (dequeued == 2 || bad) buf->flags = V4L2_BUF_FLAG_ERROR;
    }
    if (op == VIDIOC_STREAMOFF) ++stops;
    if (op == VIDIOC_STREAMOFF || (fail_start && op == VIDIOC_STREAMON) ||
        (fail_queue && op == VIDIOC_QBUF)) {
        errno = EIO;
        return -1;
    }
    return 0;
}

void *fake_mmap(void *addr, size_t size, int prot, int flags, int fd, off_t offset) {
    return pixels;
}
int fake_munmap(void *addr, size_t size) {
    ++releases;
    errno = EIO;
    return -1;
}
int fake_poll(struct pollfd *fds, nfds_t count, int timeout) {
    assert(timeout <= 100);
    fds->revents = poll_events;
    return poll_result;
}

int main(void) {
    unsigned char output[sizeof pixels];
    struct camera_stream *s = sitting_camera_start(1);
    assert(s);
    // Each wait and warm-up buffer returns control to the preview.
    poll_result = 0;
    assert(sitting_camera_frame(s, output, sizeof output) == 0 && dequeued == 0);
    poll_result = 1;
    for (int i = 0; i < 4; ++i)
        assert(sitting_camera_frame(s, output, sizeof output) == 0);
    for (unsigned char i = 0; i < 5; ++i) {
        empty = 1;
        assert(sitting_camera_frame(s, output, sizeof output) == -2);
        empty = 0;
        bad = 1;
        assert(sitting_camera_frame(s, output, sizeof output) == -2);
        bad = 0;
        memset(pixels, i, sizeof pixels);
        assert(sitting_camera_frame(s, output, sizeof output) == sizeof pixels);
        assert(output[0] == i);
    }
    bad = 1;
    for (int i = 0; i < 3; ++i)
        assert(sitting_camera_frame(s, output, sizeof output) == -2);
    assert(sitting_camera_frame(s, output, sizeof output) == -2);
    bad = 0;
    poll_result = 0;
    for (int i = 0; i < 19; ++i)
        assert(sitting_camera_frame(s, output, sizeof output) == 0);
    assert(sitting_camera_frame(s, output, sizeof output) < 0);
    poll_result = 1;
    assert(queued == dequeued + 1); /* initial queue and one return per frame */
    memset(output, 0x5a, sizeof output);
    assert(sitting_camera_frame(s, output, sizeof output - 1) < 0);
    assert(output[0] == 0x5a);
    poll_events = POLLHUP | POLLIN;
    assert(sitting_camera_frame(s, output, sizeof output) < 0);
    poll_events = POLLIN;
    fail_queue = 1;
    assert(sitting_camera_frame(s, output, sizeof output) < 0);
    assert(sitting_camera_stop(s) < 0 && stops == 1 && releases == 1);
    fail_queue = 0;
    fail_start = 1;
    assert(!sitting_camera_start(1) && stops == 1 && releases == 2);
}
