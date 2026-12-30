# Compiles LososVsock (darwin-vsock.nix, which sets `source` and `generated`).
# shellcheck shell=bash

xnu=$source/src/Kernel/xnu
extensions=$source/src/Kernel/Extensions

mkdir -p stubs/mach objects sdk/usr/lib
# shellcheck disable=SC2154
for name in $generated; do
  touch "stubs/mach/$name.h"
done

# What PureDarwin's kernel and its extensions are compiled with. The headers
# are the kernel's own, so their warnings are not this program's.
flags=(
  -target x86_64-apple-macos14 -O2 -Wall -nostdinc
  -mkernel -fno-builtin -fno-common -fno-stack-protector
  -DKERNEL -DKERNEL_PRIVATE -DPRIVATE -D__PRIVATE_SPI__
  -DTARGET_OS_OSX=1 -DTARGET_CPU_X86_64=1
  # Built-ins that only Apple's Clang has.
  -include "$xnu/pd_apple_builtins.h"
  -Wno-c99-designator -Wno-deprecated-declarations
  -Wno-inconsistent-missing-override -Wno-reorder-init-list
)
for folder in \
  "$extensions/IOPCIFamily/include" "$extensions/IOVirtIOFamily" \
  "$xnu"/{bsd,osfmk,libkern,iokit,.,EXTERNAL_HEADERS,pexpert,libsa,osfmk/libsa} \
  stubs "$source/src/Libraries/AvailabilityVersions/include"; do
  flags+=(-isystem "$folder")
done

for file in *.cpp; do
  clang++ "${flags[@]}" -Werror -std=gnu++17 -fapple-kext -fno-exceptions -fno-rtti \
    -c "$file" -o "objects/$file.o"
done

# How the kernel starts and stops an extension: libkmod's two functions, and
# the record they are named in, which Xcode writes for a Mac's.
for file in c_start c_stop; do
  clang "${flags[@]}" -c "$xnu/libkern/kmod/$file.c" -o "objects/$file.o"
done
cat >record.c <<'EOF'
#include <mach/kmod.h>
extern kern_return_t _start(kmod_info_t *, void *);
extern kern_return_t _stop(kmod_info_t *, void *);
__attribute__((visibility("default")))
KMOD_EXPLICIT_DECL(org.losos.driver.Vsock, "1.0.0", _start, _stop)
__private_extern__ kmod_start_func_t *_realmain = 0;
__private_extern__ kmod_stop_func_t *_antimain = 0;
__private_extern__ int _kext_apple_cc = __APPLE_CC__;
EOF
clang "${flags[@]}" -c record.c -o objects/record.o

# The names of the kernel's are resolved when it is joined with the kernel.
cat >sdk/usr/lib/libSystem.tbd <<'EOF'
--- !tapi-tbd
tbd-version: 4
targets: [ x86_64-macos ]
install-name: '/usr/lib/libSystem.B.dylib'
...
EOF
ld64.lld -arch x86_64 -platform_version macos 14.0 14.0 -no_fixup_chains -bundle \
  -undefined dynamic_lookup -syslibroot sdk -lSystem objects/*.o -o LososVsock

# These two would be taken from the kernel, and it would then not start.
if llvm-nm --undefined-only LososVsock | grep -E ' __(start|stop)$'; then
  echo "darwin-vsock: _start and _stop are missing" >&2
  exit 1
fi
