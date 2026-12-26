# Cameras in machines of their own: a v4l2loopback device for each
# camera machine's socket, which apps open as a camera, and which streams
# from the machine only while one reads it (camera.rs). The module makes
# none of its own (peripherals.nix loads it); `cameras` makes them.
{ lib, pkgs, ... }:

{
  systemd.services.losos-peripherals-cameras = {
    description = "Make cameras of the cameras in machines of their own";
    wantedBy = [ "multi-user.target" ];
    after = [ "systemd-modules-load.service" ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-peripherals} cameras --dir /run/losos-peripherals/camera";
      Restart = "always";
      RestartSec = 1;
      # It reads sockets and writes frames, and needs nothing else.
      PrivateNetwork = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      NoNewPrivileges = true;
    };
  };
}
