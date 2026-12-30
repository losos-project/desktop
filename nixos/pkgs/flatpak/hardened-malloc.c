// What hardened_malloc needs besides its own code to be preloaded into every
// app. hardened-malloc.nix adds it to h_malloc.c, which defines EXPORT.

#include <stddef.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <unistd.h>

// GLib frees through these two. A browser's own allocator does not define
// them, so memory of its malloc came here. `free` is looked up, which finds
// the allocator that the program uses. The size is not compared: apps that
// pass a wrong one work elsewhere.
EXPORT void free_sized(void *p, size_t size) {
    (void)size;
    free(p);
}

EXPORT void free_aligned_sized(void *p, size_t alignment, size_t size) {
    (void)alignment;
    (void)size;
    free(p);
}

// Chromium's code, which Spotify has as a library, calls glibc's allocator by
// these names, also for memory that came from `malloc`. They are not looked
// up: a program's own `malloc` may call them.
#define LIBC_NAME(name)                                                        \
    EXPORT __typeof__(name) __libc_##name __attribute__((alias(#name), copy(name)))

LIBC_NAME(malloc);
LIBC_NAME(calloc);
LIBC_NAME(realloc);
LIBC_NAME(memalign);
LIBC_NAME(free);

// GNOME's picture loaders limit their address space, of which hardened_malloc
// reserves terabytes at its start. The same limit on the memory that can be
// written stops a loader that takes too much, and leaves the reserved part
// out.
EXPORT int prlimit(pid_t pid, enum __rlimit_resource resource,
                   const struct rlimit *limit, struct rlimit *old) {
    int which = resource;
    if (which == RLIMIT_AS && limit != NULL) {
        which = RLIMIT_DATA;
    }
    return (int)syscall(SYS_prlimit64, pid, which, limit, old);
}

EXPORT int prlimit64(pid_t pid, enum __rlimit_resource resource,
                     const struct rlimit64 *limit, struct rlimit64 *old) {
    return prlimit(pid, resource, (const struct rlimit *)limit,
                   (struct rlimit *)old);
}

EXPORT int setrlimit(__rlimit_resource_t resource, const struct rlimit *limit) {
    return prlimit(0, resource, limit, NULL);
}

EXPORT int setrlimit64(__rlimit_resource_t resource,
                       const struct rlimit64 *limit) {
    return prlimit(0, resource, (const struct rlimit *)limit, NULL);
}
