# The package portal (docs/packages.md): any app, a sandboxed one too, hands
# it one package, and it opens in the system it is for: Windows, Android, iOS,
# macOS or Flatpak. It asks the person first, with the dialog of the portal
# machine (portal-backend.nix). D-Bus starts it at the first request.
#
# Its name is under org.freedesktop.portal, which Flatpak lets every app call.
{ lib, pkgs, ... }:

let
  busName = "org.freedesktop.portal.losos.Packages";
  package = pkgs.losos-packages;
  activation = pkgs.writeTextDir "share/dbus-1/services/${busName}.service" ''
    [D-BUS Service]
    Name=${busName}
    Exec=${lib.getExe package} serve
    SystemdService=losos-packages.service
  '';
in
{
  environment.systemPackages = [ package ];
  services.dbus.packages = [ activation ];

  xdg.mime = {
    enable = true;
    # The Store shows what a package is and which system it is for, and hands
    # it over there when the person says so.
    defaultApplications = lib.genAttrs package.mimeTypes (_: [
      "org.derisk.store.desktop"
      "losos-packages-open.desktop"
    ]);
  };

  systemd.user.services.losos-packages = {
    description = "Open packages in the systems they are for";
    # Podman, newuidmap and the systems' commands come from the user manager's
    # PATH, which NixOS's default one for a unit would hide.
    enableDefaultPath = false;
    serviceConfig = {
      Type = "dbus";
      BusName = busName;
      ExecStart = "${lib.getExe package} serve";
      Slice = "session.slice";
      # A package waits on a thread for as long as its system's setup takes.
      TasksMax = 512;
    };
  };
}
