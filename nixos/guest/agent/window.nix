# How the Agent's window is drawn in its machine (../agent.nix) and carried to
# the host's desktop.
{ lib, pkgs, ... }:

{
  # The guest's display, as common/display.nix's: a waypipe server whose socket
  # every app here takes for a compositor, each connection a vsock stream to
  # the host's desktop, which frames the Agent's window as this machine's.
  systemd.user.services.waypipe = {
    description = "Show this machine's windows on the host's desktop";
    wantedBy = [ "default.target" ];
    serviceConfig = {
      ExecStart = lib.escapeShellArgs [
        (lib.getExe pkgs.waypipe)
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
  systemd.user.settings.Manager.DefaultEnvironment =
    "WAYLAND_DISPLAY=wayland-0 XDG_SESSION_TYPE=wayland";

  # Mesa's software renderers, as in common/display.nix: no GPU here, and the
  # Agent draws with GPUI.
  hardware.graphics.enable = true;
  # service.nix's minimal profile goes without fonts' configuration and
  # the icon and MIME databases, which a window needs.
  fonts.fontconfig.enable = true;
  xdg.icons.enable = true;
  xdg.mime.enable = true;
  fonts.enableDefaultPackages = true;
  fonts.packages = [
    pkgs.inter
    pkgs.nerd-fonts.hack
  ];
  fonts.fontconfig.defaultFonts.sansSerif = [ "Inter" ];
}
