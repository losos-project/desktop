# What derisk's own Flatpaks get back of what every app loses
# (docs/flatpak-sandbox.md): the files of whoever uses them, and starting the
# computer's own programs. They are the system's file manager, settings and
# terminal, only without waiting for a new image. The calculator and the
# monitor only see derisk's settings.
#
# Flatpak reads /etc/flatpak/overrides/losos/<app> after the file for all
# apps, for one that came from the remote losos and is the system's. A copy
# that a person installed for themselves gets nothing back.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  folders = filesystems: { Context = { inherit filesystems; }; };
  # The look the person chose.
  look = "xdg-config/derisk:ro;";
  # The lists and icons of other systems' apps, and what the phone has.
  otherStores = "/var/lib/losos-catalogues:ro;xdg-cache/losos-catalogues:ro;xdg-data/android-app-support:ro;";
  # Drives and memory cards are not in the home folder. In xdg-run/derisk the
  # session answers.
  everything = folders "host;xdg-run/derisk;${systems}";
  # The files of other systems, which Router opens (router.nix).
  systems = "xdg-run/losos-router;";
  # Which machines there are and run, and their screens.
  keeper = "/var/lib/losos-machine-definitions:ro;/run/losos-machines:ro;/run/losos-machine-screens;";
  # A system without branding.nix has no brand, as in the Flatpak tests.
  brand = config.losos.branding.wallpaper or null;
  wallpaper = lib.optionalString (brand != null) "${brand}:ro;";
  machines = folders "home;xdg-run/derisk;${keeper}" // programs;
  programs."Session Bus Policy"."org.freedesktop.Flatpak" = "talk";

  apps = {
    # Its plugins are WebAssembly, and it starts apps that draw without the
    # card, so it may make machine code while it runs (docs/jit.md).
    Shell = lib.recursiveUpdate (
      folders "host;/var/lib/flatpak:ro;xdg-run/pipewire-0;${keeper}" // programs
    ) { Context.features = "jit;"; };
    agent = everything // programs;
    calculator = folders look;
    compatibility = machines;
    editor = everything;
    # And which of the computer's own drives are open (files-drives.nix).
    files = folders "host;xdg-run/derisk;${systems}/run/losos-files-drives:ro;" // programs;
    inherit machines;
    monitor = folders look;
    # And the keys of the remotes, to give a person one for themselves, and
    # the default wallpaper, which it shows.
    settings = folders "home;xdg-run/derisk;/var/lib/flatpak:ro;${wallpaper}" // programs;
    # A package that it opens can be anywhere. It tells the session how far its
    # updates are.
    store =
      folders "host:ro;xdg-run/derisk;/var/lib/flatpak:ro;xdg-data/flatpak:ro;${look}${otherStores}"
      // programs;
    terminal = everything // programs;
    viewer = everything;
  };
in
{
  config = lib.mkIf (config.losos.flatpak.url != null) {
    environment.etc = lib.mapAttrs' (
      name: permissions:
      lib.nameValuePair "flatpak/overrides/losos/org.derisk.${name}" {
        source = (pkgs.formats.ini { }).generate "org.derisk.${name}" permissions;
      }
    ) apps;
  };
}
