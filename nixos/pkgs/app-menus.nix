# What an app on Firefox's engine lacks to hand its menu bar to the top bar
# (src/losos-app-machine/src/menus.rs). The launcher puts this folder where
# the app looks for the computer's settings, /app/etc/<name>: `defaults/pref`
# is read there by the app and holds unless the person sets otherwise, and
# the launcher names `lib` to the linker.
#
# The app's process has GTK and GLib loaded when it asks for the library, so
# the copy names no folder to take them from and refers to nothing in the
# Nix store, which the app does not see.
{
  runCommand,
  libdbusmenu-gtk3,
  nukeReferences,
  patchelf,
  writeText,
}:

let
  settings = writeText "losos.js" ''
    pref("widget.gtk.global-menu.enabled", true);
    pref("widget.gtk.global-menu.wayland.enabled", true);
  '';
in
runCommand "losos-app-menus"
  {
    nativeBuildInputs = [
      nukeReferences
      patchelf
    ];
    allowedReferences = [ ];
  }
  ''
    install -Dm 644 ${settings} $out/defaults/pref/losos.js
    for library in glib gtk3; do
      install -Dm 755 -t $out/lib ${libdbusmenu-gtk3}/lib/libdbusmenu-$library.so.4
    done
    patchelf --remove-rpath $out/lib/*
    nuke-refs $out/lib/*
  ''
