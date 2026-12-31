# What the allocator of Flathub's runtimes changes in lookups of functions
# (pkgs/flatpak/hardened-malloc.c). Without it the program passes memory of
# one allocator to the other and stops. The library is built without jumps to
# other functions at its end, so that a lookup has the library as its caller.
{ pkgs }:

let
  malloc = pkgs.callPackage ../pkgs/flatpak/hardened-malloc.nix { };
in
pkgs.runCommandCC "losos-desktop-flatpak-allocator" { } ''
  mkdir near
  echo 'int near;' | $CC -x c -shared -fPIC - -o near/libnear.so
  $CC -Wall -Werror -DPART -fno-optimize-sibling-calls -shared -fPIC ${./flatpak-allocator.c} \
    -o libpart.so -Wl,-rpath,'$ORIGIN/near'
  $CC -Wall -Werror ${./flatpak-allocator.c} -o app
  ./app $PWD/libpart.so
  LD_PRELOAD=${malloc}/lib/libhardened_malloc.so ./app $PWD/libpart.so
  touch $out
''
