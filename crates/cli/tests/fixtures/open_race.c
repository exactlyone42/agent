#define _GNU_SOURCE
#include <fcntl.h>
#include <errno.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

static int descriptor_matches(int fd, const char *variable) {
    const char *target = getenv(variable);
    if (!target) {
        return 0;
    }
    char descriptor[64];
    char path[4096];
    snprintf(descriptor, sizeof(descriptor), "/proc/self/fd/%d", fd);
    ssize_t length = readlink(descriptor, path, sizeof(path) - 1);
    if (length < 0) {
        return 0;
    }
    path[length] = '\0';
    size_t target_length = strlen(target);
    if (target_length > 0 && target[target_length - 1] == '/') {
        return strncmp(path, target, target_length) == 0;
    }
    return strcmp(path, target) == 0;
}

ssize_t write(int fd, const void *buffer, size_t count) {
    if (descriptor_matches(fd, "AGENT_TEST_FAIL_WRITE")) {
        errno = EFBIG;
        return -1;
    }
    if (descriptor_matches(fd, "AGENT_TEST_DISK_FULL")) {
        errno = ENOSPC;
        return -1;
    }
    return syscall(SYS_write, fd, buffer, count);
}

ssize_t pwrite64(int fd, const void *buffer, size_t count, off64_t offset) {
    if (descriptor_matches(fd, "AGENT_TEST_DISK_FULL")) {
        errno = ENOSPC;
        return -1;
    }
    return syscall(SYS_pwrite64, fd, buffer, count, offset);
}

int open64(const char *path, int flags, ...) {
    mode_t mode = 0;
    if (flags & O_CREAT) {
        va_list args;
        va_start(args, flags);
        mode = va_arg(args, int);
        va_end(args);
    }
    const char *target = getenv("AGENT_TEST_REPLACE_INPUT");
    const char *blocked = getenv("AGENT_TEST_BLOCK_INPUT");
    const char *notify = getenv("AGENT_TEST_BLOCK_NOTIFY_FD");
    if (blocked && notify && strcmp(path, blocked) == 0) {
        if (write(atoi(notify), "1", 1) != 1) {
            _exit(125);
        }
        for (;;) {
            pause();
        }
    }
    const char *backup = getenv("AGENT_TEST_ORIGINAL_INPUT");
    if (target && backup && strcmp(path, target) == 0) {
        if (rename(target, backup) != 0) {
            _exit(125);
        }
        const char *kind = getenv("AGENT_TEST_REPLACEMENT_KIND");
        const char *replacement = getenv("AGENT_TEST_REPLACEMENT_FILE");
        int result;
        if (kind && strcmp(kind, "fifo") == 0) {
            result = mkfifo(target, 0600);
        } else if (kind && replacement && strcmp(kind, "file") == 0) {
            result = link(replacement, target);
        } else if (kind && replacement && strcmp(kind, "symlink") == 0) {
            result = symlink(replacement, target);
        } else {
            result = mkdir(target, 0700);
        }
        if (result != 0) {
            _exit(125);
        }
    }
    return syscall(SYS_openat, AT_FDCWD, path, flags, mode);
}

int fsync(int fd) {
    if (descriptor_matches(fd, "AGENT_TEST_FAIL_SYNC")) {
        errno = EIO;
        return -1;
    }
    if (descriptor_matches(fd, "AGENT_TEST_BLOCK_SYNC")) {
        const char *notify = getenv("AGENT_TEST_SYNC_NOTIFY");
        const char *release = getenv("AGENT_TEST_SYNC_RELEASE");
        char value;
        if (!notify || !release || write(atoi(notify), "1", 1) != 1 || read(atoi(release), &value, 1) != 1) {
            _exit(125);
        }
    }
    return syscall(SYS_fsync, fd);
}
