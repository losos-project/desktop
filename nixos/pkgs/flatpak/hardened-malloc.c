// What hardened_malloc needs besides its own code to be preloaded into every
// app. hardened-malloc.nix adds it to h_malloc.c, which defines EXPORT.

#include <dlfcn.h>
#include <gnu/libc-version.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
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

// glibc's own function of a name that this library defines too. The version is
// the oldest one on x86-64, which every later glibc still has.
static void *of_glibc(const char *name) {
    return dlvsym(RTLD_NEXT, name, "GLIBC_2.2.5");
}

// With RTLD_DEEPBIND a library finds glibc's allocator before this one, and
// frees memory there that came from here. The jump keeps the program's address
// as the caller's, whose library path and scope count.
EXPORT void *dlopen(const char *file, int mode) {
    static void *(*next)(const char *, int);
    if (next == NULL) {
        next = of_glibc("dlopen");
    }
    __attribute__((musttail)) return next(file, mode & ~RTLD_DEEPBIND);
}

// This library's own functions, whatever the program defines by these names.
#define OWN(name)                                                              \
    static __typeof__(name) own_##name __attribute__((alias(#name), copy(name)))

OWN(malloc);
OWN(calloc);
OWN(realloc);
OWN(free);
OWN(memalign);
OWN(aligned_alloc);
OWN(posix_memalign);
OWN(valloc);
OWN(pvalloc);
OWN(malloc_usable_size);

static void *own(const char *name) {
#define ENTRY(name) {#name, (void *)own_##name}
    static const struct {
        const char *name;
        void *function;
    } all[] = {
        ENTRY(malloc),        ENTRY(calloc),         ENTRY(realloc),
        ENTRY(free),          ENTRY(memalign),       ENTRY(aligned_alloc),
        ENTRY(posix_memalign), ENTRY(valloc),        ENTRY(pvalloc),
        ENTRY(malloc_usable_size),
    };
    for (size_t i = 0; i < sizeof(all) / sizeof(all[0]); i++) {
        if (strcmp(all[i].name, name) == 0) {
            return all[i].function;
        }
    }
    return NULL;
}

static bool is_glibc(const void *function) {
    Dl_info found, glibc;
    return dladdr(function, &found) != 0 &&
           dladdr((void *)gnu_get_libc_version, &glibc) != 0 &&
           found.dli_fbase == glibc.dli_fbase;
}

// Chromium's code and Go's programs ask for glibc's allocator by its handle, or
// for the next one after themselves, and pass it memory from here. Both get
// this library's functions. All other lookups stay as they are, again with the
// caller's address.
EXPORT void *dlsym(void *restrict handle, const char *restrict name) {
    static void *(*next)(void *, const char *);
    if (next == NULL) {
        next = of_glibc("dlsym");
    }
    void *mine = own(name);
    if (mine == NULL || handle == RTLD_DEFAULT) {
        __attribute__((musttail)) return next(handle, name);
    }
    if (handle == RTLD_NEXT) {
        return mine;
    }
    void *found = next(handle, name);
    return found != NULL && is_glibc(found) ? mine : found;
}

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
