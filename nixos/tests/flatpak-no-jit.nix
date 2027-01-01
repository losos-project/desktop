# The engines that a library in Flathub's runtimes tells to do without machine
# code (pkgs/flatpak/no-jit.c): GNOME's JavaScript and LuaJIT. Both stop at
# their start where the kernel refuses them memory for it, and run with the
# library. Where nothing is refused, the library changes nothing.
{ pkgs }:

let
  noJit = pkgs.callPackage ../pkgs/flatpak/no-jit.nix { };
in
pkgs.runCommandCC "losos-desktop-flatpak-no-jit" { buildInputs = [ pkgs.luajit ]; } ''
  $CC -Wall -Werror ${./flatpak-no-jit.c} -I${pkgs.luajit}/include/luajit-2.1 -lluajit-5.1 -o app
  export HOME=$TMPDIR preload=${noJit}/lib/libno_jit.so
  script='let sum = 0; for (let i = 0; i < 100000; i++) sum += i % 7; print(`sum ''${sum}`)'
  gjs() { ./app "$1" ${pkgs.gjs}/bin/gjs -c "$script" | grep -qx 'sum 299995'; }

  ! gjs refused || { echo "gjs runs without the library"; exit 1; }
  LD_PRELOAD=$preload gjs refused
  LD_PRELOAD=$preload gjs allowed
  ! ./app refused ./app lua || { echo "LuaJIT runs without the library"; exit 1; }
  LD_PRELOAD=$preload ./app refused ./app lua | grep -qxP 'false\t299995'
  LD_PRELOAD=$preload ./app allowed ./app lua | grep -qxP 'true\t299995'
  touch $out
''
