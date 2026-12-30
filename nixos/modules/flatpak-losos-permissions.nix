# What derisk's own Flatpaks get back of what every app loses
# (docs/flatpak-sandbox.md): the files of whoever uses them, and starting the
# computer's own programs. They are the system's file manager, settings and
# terminal, only without waiting for a new image. The calculator and the
# monitor ask for neither.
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
  # Drives and memory cards are not in the home folder.
  everything = folders "host;";
  home = folders "home;";
  programs."Session Bus Policy"."org.freedesktop.Flatpak" = "talk";

  apps = {
    Shell = folders "host;/var/lib/flatpak:ro;xdg-run/pipewire-0;" // programs;
    agent = everything // programs;
    android = home // programs;
    editor = everything;
    files = everything // programs;
    machines = home // programs;
    macos = home // programs;
    settings = home // programs;
    store = folders "/var/lib/flatpak:ro;xdg-data/flatpak:ro;" // programs;
    terminal = everything // programs;
    viewer = everything;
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
