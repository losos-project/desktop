# draws.c for 64-bit and 32-bit Windows, once for each way to draw: a program
# reads from its own name what to draw with.
{ pkgsCross, runCommand }:

let
  build =
    cross: bits:
    cross.callPackage (
      { stdenv, windows }:
      stdenv.mkDerivation {
        name = "windows-card-draws-${bits}";
        src = ./.;
        buildInputs = [
          windows.mcfgthreads
          windows.pthreads
        ];
        buildPhase = ''
          $CC -Wall -Wextra -Werror -O2 -static -mwindows -o draws.exe draws.c \
            -ld3d11 -ld3d12 -ldxgi -lopengl32 -lgdi32
        '';
        installPhase = ''
          for api in direct3d11 direct3d12 opengl; do
            install -D draws.exe "$out/$api-${bits}.exe"
          done
        '';
      }
    ) { };
in
runCommand "windows-card-test" { } ''
  mkdir "$out"
  cp ${build pkgsCross.mingw-msvcrt-x86_64 "64"}/*.exe ${build pkgsCross.mingw-msvcrt-i686 "32"}/*.exe "$out"
  cp ${./install.cmd} "$out/install.cmd"
''
