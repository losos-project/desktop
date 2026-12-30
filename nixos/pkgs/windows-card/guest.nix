# What Windows needs to draw with the PC's card (docs/windows-graphics.md),
# as the setup puts it in C:\OEM\card: windows-card-server, and the libraries
# for 64-bit and for 32-bit programs. install-quiet.bat installs it
# (windows-guest-install.nix).
{
  linkFarm,
  pkgsCross,
  mesa,
  directx-headers,
  venus-protocol,
  wine64Packages,
}:

let
  libraries =
    cross:
    cross.callPackage ./libraries.nix {
      # The sources, which are the same for every system.
      inherit mesa directx-headers venus-protocol;
      # For its `widl`, which runs here.
      wine = wine64Packages.minimal;
    };
in
linkFarm "windows-card-guest" {
  "windows-card-server.exe" = "${
    pkgsCross.mingw-msvcrt-x86_64.callPackage ./server.nix { }
  }/bin/windows-card-server.exe";
  x64 = libraries pkgsCross.mingw-msvcrt-x86_64;
  x86 = libraries pkgsCross.mingw-msvcrt-i686;
}
