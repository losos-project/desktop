// The apps of flatpak-allocator.nix, in one file: the program, and with PART
// a library of it.

#define _GNU_SOURCE
#include <dlfcn.h>
#include <malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef PART

// As Godot's libraries do: takes back what the program gave out.
void take_back(void *p) {
    free(p);
}

// As Chromium's code does: asks for the function after its own.
size_t next_size(void *p) {
    size_t (*size)(void *) = dlsym(RTLD_NEXT, "malloc_usable_size");
    return size(p);
}

// Only this library's RUNPATH leads to the other one.
void *open_near(void) {
    return dlopen("libnear.so", RTLD_NOW);
}

// The first is this library's own, the next one the C library's.
int puts(const char *text) {
    static int inside;
    if (inside++ > 0) {
        return EOF;
    }
    int (*next)(const char *) = dlsym(RTLD_NEXT, "puts");
    return next(text);
}

#else

static void need(int holds, const char *what) {
    if (!holds) {
        fprintf(stderr, "failed: %s\n", what);
        exit(1);
    }
}

int main(int argc, char **argv) {
    need(argc == 2, "a library as argument");
    void *part = dlopen(argv[1], RTLD_NOW | RTLD_DEEPBIND);
    need(part != NULL, "opening the library");
    void (*take_back)(void *) = dlsym(part, "take_back");
    size_t (*next_size)(void *) = dlsym(part, "next_size");
    void *(*open_near)(void) = dlsym(part, "open_near");
    int (*own_puts)(const char *) = dlsym(part, "puts");

    char *text = malloc(100);
    strcpy(text, "from the allocator");
    need(next_size(text) == malloc_usable_size(text), "the next function");
    take_back(text);

    // As Go's programs do: asks a library of the system for `free`.
    void *libc = dlopen("libc.so.6", RTLD_NOW);
    need(dlsym(libc, "free") == (void *)free, "the C library's free");
    need(dlsym(RTLD_DEFAULT, "free") == (void *)free, "the program's free");
    need(dlsym(libc, "no_such_function") == NULL && dlerror() != NULL,
         "an error for a function that is not there");

    need(open_near() != NULL, "a library on the caller's path");
    need(own_puts("lookups work") != EOF, "the function after the caller's");
    return 0;
}

#endif
