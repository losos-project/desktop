# How a machine with no screen (../common.nix) draws its apps and shows their
# windows on the host's desktop.
{ lib, pkgs, ... }:

let
  # Without the video it could send windows as, which nothing here asks for
  # and which would bring all of FFmpeg.
  waypipe = pkgs.waypipe.overrideAttrs (old: {
    mesonFlags = (old.mesonFlags or [ ]) ++ [ "-Dwith_video=disabled" ];
    buildInputs = lib.remove pkgs.ffmpeg_8 old.buildInputs;
    runtimeDependencies = lib.remove pkgs.ffmpeg_8.lib old.runtimeDependencies;
  });
in
{
  # The guest's display: a waypipe server whose socket, wayland-0 in the
  # user's runtime directory, every app connects to as if it were a
  # compositor. Each connection becomes a vsock stream to the host (address
  # 2, port 7350), where the desktop's gate takes it. --no-gpu, because the
  # guest has no GPU and its apps draw into shared memory (llvmpipe and
  # lavapipe below), which is what waypipe then carries.
  systemd.user.services.waypipe = {
    description = "Show this machine's apps on the host's desktop";
    wantedBy = [ "default.target" ];
    serviceConfig = {
      ExecStart = lib.escapeShellArgs [
        (lib.getExe waypipe)
        "--vsock"
        "--socket"
        "2:7350"
        "--no-gpu"
        "--display"
        "wayland-0"
        "server"
        "--"
        "${pkgs.coreutils}/bin/sleep"
        "infinity"
      ];
      Restart = "always";
    };
  };
  # X11 for the apps built only for it, such as the eID klient (eid.nix):
  # xwayland-satellite is an X server that makes each X11 window a
  # Wayland one, which waypipe then carries like any other.
  systemd.user.services.xwayland-satellite = {
    description = "Show this machine's X11 apps through its waypipe";
    wantedBy = [ "default.target" ];
    after = [ "waypipe.service" ];
    bindsTo = [ "waypipe.service" ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.xwayland-satellite} :0";
      Restart = "always";
      RestartSec = 1;
    };
  };
  # Every unit of the user's manager draws on those sockets: the apps
  # losos-guest-run starts and the portal's dialogs alike.
  systemd.user.settings.Manager.DefaultEnvironment =
    "WAYLAND_DISPLAY=wayland-0 DISPLAY=:0 XDG_SESSION_TYPE=wayland";

  # Mesa's software renderers, OpenGL and Vulkan: the guest has no GPU, and
  # derisk's GPUI apps need Vulkan.
  hardware.graphics = {
    enable = true;
    package = pkgs.callPackage ../../pkgs/machine-mesa.nix { };
  };
}
