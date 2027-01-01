# Programs that LosOS starts itself, kept out of the search and the app
# grid. They stay installed, and so do their entries: derisk takes a
# window's icon and name from its entry, and NoDisplay changes neither.
#
# - Looking Glass shows the gaming machine's picture, and
#   `losos-gaming show` opens it (gaming.nix). Alone it has nothing to show.
# - "Manage Printing" opens CUPS's web page, which is off
#   (peripherals-printers.nix).
# - Remote Viewer shows a machine's own screen (hypervisor.nix). For other
#   computers the Store has better apps.
#
# The build fails when a program no longer has the entry named here.
{ lib, ... }:

{
  environment.extraSetup = ''
    for app in ${
      lib.escapeShellArgs [
        "looking-glass-client"
        "cups"
        "remote-viewer"
      ]
    }; do
      entry=$out/share/applications/$app.desktop
      sed -e '/^NoDisplay=/d' -e 's/^\[Desktop Entry\]$/&\nNoDisplay=true/' "$entry" > hidden.desktop
      rm "$entry"
      mv hidden.desktop "$entry"
      grep -qx NoDisplay=true "$entry"
    done
  '';
}
