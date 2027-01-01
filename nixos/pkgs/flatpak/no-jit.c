// Tells engines that stop without machine code to do without it, in apps that
// Flatpak keeps from making any (docs/jit.md). Preloaded beside the allocator
// by runtime.nix. Engines with a variable for it are told by the launcher.

#include <dlfcn.h>
#include <stdbool.h>
#include <stddef.h>
#include <sys/prctl.h>

#ifndef PR_GET_MDWE
#define PR_GET_MDWE 66
#endif

#define EXPORT __attribute__((visibility("default")))

static bool blocked(void) { return prctl(PR_GET_MDWE, 0L, 0L, 0L, 0L) > 0; }

// Firefox's engine, which GNOME's apps in JavaScript have through gjs. It
// makes its first machine code at its start, whatever is switched off later.
// JS::DisableJitBackend() has to come before JS_Init(), which is a call of
// this function, which newer releases give a second argument.
static void without_jit(void) {
    void (*disable)(void) = dlsym(RTLD_DEFAULT, "_ZN2JS17DisableJitBackendEv");
    if (disable != NULL && blocked()) {
        disable();
    }
}

#define INIT(name, parameters, arguments)                                      \
    EXPORT const char *name parameters {                                       \
        const char *(*next) parameters = dlsym(RTLD_NEXT, #name);              \
        without_jit();                                                         \
        return next arguments;                                                 \
    }

INIT(_ZN2JS6detail25InitWithFailureDiagnosticEb, (bool debug), (debug))
INIT(_ZN2JS6detail25InitWithFailureDiagnosticEbNS0_12FrontendOnlyE,
     (bool debug, int frontend), (debug, frontend))

// LuaJIT, as a library of an app's. This opens the `jit` library, which
// switches its compiler on.
EXPORT void luaL_openlibs(void *state) {
    void (*next)(void *) = dlsym(RTLD_NEXT, "luaL_openlibs");
    int (*set_mode)(void *, int, int) = dlsym(RTLD_DEFAULT, "luaJIT_setmode");
    next(state);
    if (set_mode != NULL && blocked()) {
        set_mode(state, 0, 0); // LUAJIT_MODE_ENGINE, LUAJIT_MODE_OFF
    }
}
