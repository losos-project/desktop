# The portals of the Agent's machine (../agent.nix), answered by the portal
# machine's dialogs.
{ lib, pkgs, ... }:

{
  # The portals' dialogs, from the portal machine.
  imports = [ ../../modules/portal-backend.nix ];

  # Portals, as common.nix's. Opening and saving a file, and picking a
  # folder for a project, are the portal machine's dialogs, through the
  # host's relay, which hands this machine a copy of what the person
  # picked and takes it back when the Agent saves it, and only while the
  # person whose machine this is (agent.nix's <pm:person>) is in front.
  # Nothing else here is a portal's: the Agent's links go through
  # agent.nix's xdg-open, and it reads the desktop's theme itself.
  losos.portalBackend = {
    enable = true;
    inMachine = true;
  };
  # What xdg.portal.enable would install, without the xdg-utils it adds:
  # its scripts are Perl, which service.nix's perlless profile refuses, and
  # xdg-open here is agent.nix's.
  # No FUSE, whose fusermount3 would be another SUID program: its document
  # portal shares files with sandboxed apps, and the Agent and its tools
  # are not one.
  services.dbus.packages = [ pkgs.xdg-desktop-portal ];
  systemd.packages = [ pkgs.xdg-desktop-portal ];
  environment.pathsToLink = [ "/share/xdg-desktop-portal" ];
  environment.etc."xdg/xdg-desktop-portal/portals.conf".text = lib.generators.toINI { } {
    preferred = {
      default = "none";
      "org.freedesktop.impl.portal.FileChooser" = "losos";
      "org.freedesktop.impl.portal.Access" = "losos";
      "org.freedesktop.impl.portal.Account" = "losos";
      "org.freedesktop.impl.portal.Screenshot" = "losos";
      "org.freedesktop.impl.portal.Wallpaper" = "losos";
    };
  };
}
