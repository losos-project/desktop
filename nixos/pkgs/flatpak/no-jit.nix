# no-jit.c as a library that can be preloaded into any program of a sandbox,
# on the runtime's libc or on Nix's own: libc is all it needs.
{ runCommandCC }:

runCommandCC "losos-flatpak-no-jit" { } ''
  mkdir -p $out/lib
  $CC -Wall -Werror -O2 -shared -fPIC -fvisibility=hidden ${./no-jit.c} -o $out/lib/libno_jit.so
''
