# X11 apps' windows on a Wayland desktop.
#
# Its Xwayland listens on its folder's socket alone. The abstract one, which
# has no folder, is every app's that has the network, and Flatpak keeps those
# from its apps with an error that makes an X11 app give up before it tries the
# other (docs/flatpak-sandbox.md).
#
# The patch is for windows whose largest size is below their smallest, or
# negative. The compositor ended every X11 window for one of those.
{
  lib,
  writeShellScriptBin,
  xwayland,
  xwayland-satellite,
}:

(xwayland-satellite.override {
  xwayland = writeShellScriptBin "Xwayland" ''
    exec ${lib.getExe xwayland} "$@" -nolisten local
  '';
}).overrideAttrs
  (old: {
    patches = (old.patches or [ ]) ++ [ ../patches/xwayland-satellite-size-hints.patch ];
    # Of its tests, the patch's own is the one that needs no display.
    doCheck = true;
    cargoTestFlags = [ "--lib" ];
    checkFlags = [ "size_hint_tests" ];
  })
