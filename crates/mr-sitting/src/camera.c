/* Linux camera preview. The caller owns the fd and the output buffer.
 * The stream owns its mappings; closing the fd releases driver buffers. */
#include <linux/videodev2.h>
#include <poll.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>

struct capture_format {
    uint32_t width, height, stride, size, jpeg;
};

int sitting_camera_supported(int fd) {
    struct v4l2_fmtdesc fmt = {.type = V4L2_BUF_TYPE_VIDEO_CAPTURE};
    for (; ioctl(fd, VIDIOC_ENUM_FMT, &fmt) == 0; ++fmt.index) {
        if (fmt.pixelformat == V4L2_PIX_FMT_MJPEG || fmt.pixelformat == V4L2_PIX_FMT_YUYV)
            return 1;
    }
    return 0;
}

int sitting_camera_format(int fd, struct capture_format *out) {
    const uint32_t formats[] = { V4L2_PIX_FMT_MJPEG, V4L2_PIX_FMT_YUYV };
    for (unsigned i = 0; i < 2; ++i) {
        struct v4l2_format fmt = {.type = V4L2_BUF_TYPE_VIDEO_CAPTURE};
        struct v4l2_pix_format *p = &fmt.fmt.pix;
        p->width = 3264;
        p->height = 2448;
        p->pixelformat = formats[i];
        if (ioctl(fd, VIDIOC_S_FMT, &fmt) == 0 &&
            (p->pixelformat == V4L2_PIX_FMT_MJPEG || p->pixelformat == V4L2_PIX_FMT_YUYV)) {
            *out = (struct capture_format){p->width, p->height, p->bytesperline,
                                           p->sizeimage, p->pixelformat == V4L2_PIX_FMT_MJPEG};
            return 0;
        }
    }
    return -1;
}

struct camera_stream {
    int fd, active, warmup, idle_polls;
    void *maps[2];
    size_t lengths[2];
};

int sitting_camera_stop(struct camera_stream *s) {
    enum v4l2_buf_type type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    int result = 0;
    /* Each step records its success, so a retry repeats only what failed: a map
     * already released is never unmapped again (its address may be reused). */
    if (s->active) {
        if (ioctl(s->fd, VIDIOC_STREAMOFF, &type) < 0)
            result = -1;
        else
            s->active = 0;
    }
    for (unsigned i = 0; i < 2; ++i)
        if (s->maps[i] != MAP_FAILED) {
            if (munmap(s->maps[i], s->lengths[i]) < 0)
                result = -1;
            else
                s->maps[i] = MAP_FAILED;
        }
    /* A map that could not be released keeps its tracking struct, so a retry can reach it. */
    if (result == 0)
        free(s);
    return result;
}

struct camera_stream *sitting_camera_start(int fd) {
    enum v4l2_buf_type type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    struct v4l2_requestbuffers req = {.count = 2, .type = type, .memory = V4L2_MEMORY_MMAP};
    struct camera_stream *s = calloc(1, sizeof *s);
    if (!s) return NULL;
    s->fd = fd;
    s->warmup = 4;
    s->maps[0] = s->maps[1] = MAP_FAILED;
    if (ioctl(fd, VIDIOC_REQBUFS, &req) < 0 || req.count == 0)
        goto failed;
    for (unsigned i = 0; i < req.count && i < 2; ++i) {
        struct v4l2_buffer buf = {.index = i, .type = type, .memory = V4L2_MEMORY_MMAP};
        if (ioctl(fd, VIDIOC_QUERYBUF, &buf) < 0)
            goto failed;
        s->lengths[i] = buf.length;
        s->maps[i] = mmap(NULL, buf.length, PROT_READ | PROT_WRITE, MAP_SHARED, fd, buf.m.offset);
        if (s->maps[i] == MAP_FAILED || ioctl(fd, VIDIOC_QBUF, &buf) < 0)
            goto failed;
    }
    if (ioctl(fd, VIDIOC_STREAMON, &type) < 0)
        goto failed;
    s->active = 1;
    return s;
failed:
    sitting_camera_stop(s);
    return NULL;
}

int sitting_camera_frame(struct camera_stream *s, uint8_t *out, size_t capacity) {
    /* Zero yields to the terminal between polls and discarded frames. */
    struct pollfd waiting = {.fd = s->fd, .events = POLLIN};
    struct v4l2_buffer buf = {.type = V4L2_BUF_TYPE_VIDEO_CAPTURE, .memory = V4L2_MEMORY_MMAP};
    int ready = poll(&waiting, 1, 100);
    if (ready == 0)
        return ++s->idle_polls >= 20 ? -1 : 0;
    if (ready < 0 || (waiting.revents & (POLLHUP | POLLERR | POLLNVAL)) ||
        !(waiting.revents & POLLIN) || ioctl(s->fd, VIDIOC_DQBUF, &buf) < 0 ||
        buf.index >= 2 || s->maps[buf.index] == MAP_FAILED ||
        buf.bytesused > s->lengths[buf.index] || buf.bytesused > capacity)
        return -1;
    s->idle_polls = 0;
    if (s->warmup > 0 || !buf.bytesused || (buf.flags & V4L2_BUF_FLAG_ERROR)) {
        int warming = s->warmup > 0;
        if (warming)
            --s->warmup;
        if (ioctl(s->fd, VIDIOC_QBUF, &buf) < 0)
            return -1;
        /* Rust counts driver and decoder failures against one retry limit. */
        return warming ? 0 : -2;
    }
    int bytes = (int)buf.bytesused;
    memcpy(out, s->maps[buf.index], buf.bytesused);
    return ioctl(s->fd, VIDIOC_QBUF, &buf) < 0 ? -1 : bytes;
}
