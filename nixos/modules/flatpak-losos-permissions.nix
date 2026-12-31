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
  everything = folders "host;xdg-run/derisk;";
  home = folders "home;xdg-run/derisk;";
  # Which machines there are and run, and their screens.
  keeper = "/var/lib/losos-machine-definitions:ro;/run/losos-machines:ro;/run/losos-machine-screens;";
  machines = folders "home;xdg-run/derisk;${keeper}" // programs;
  programs."Session Bus Policy"."org.freedesktop.Flatpak" = "talk";

  apps = {
    Shell = folders "host;/var/lib/flatpak:ro;xdg-run/pipewire-0;${keeper}" // programs;
    agent = everything // programs;
    android = machines;
    calculator = folders look;
    editor = everything;
    fedora = machines;
    # And which of the computer's own drives are open (files-drives.nix).
    files = folders "host;xdg-run/derisk;/run/losos-files-drives:ro;" // programs;
    homeview = machines;
    ios = machines;
    ipados = machines;
    inherit machines;
    macos = machines;
    macos-arm64 = machines;
    monitor = folders look;
    settings = home // programs;
    store = folders "/var/lib/flatpak:ro;xdg-data/flatpak:ro;${look}${otherStores}" // programs;
    terminal = everything // programs;
    tvos = machines;
    ubuntu = machines;
    viewer = everything;
    watchos = machines;
    windows = machines;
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
