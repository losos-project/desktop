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
  programs."Session Bus Policy"."org.freedesktop.Flatpak" = "talk";

  apps = {
    Shell = folders "host;/var/lib/flatpak:ro;xdg-run/pipewire-0;" // programs;
    agent = everything // programs;
    android = home // programs;
    calculator = folders look;
    editor = everything;
    files = everything // programs;
    ios = home // programs;
    ipados = home // programs;
    machines = folders "home;xdg-run/derisk;/run/libvirt;" // programs;
    macos = home // programs;
    monitor = folders look;
    settings = home // programs;
    store = folders "/var/lib/flatpak:ro;xdg-data/flatpak:ro;${look}${otherStores}" // programs;
    terminal = everything // programs;
    viewer = everything;
    watchos = home // programs;
    windows = home // programs;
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
