# Focus mode for a window that fills the screen, whichever app's it is
# (docs/focus-mode.md). derisk starts derisk-fullscreen.target a few seconds
# after one does and stops it as soon as none does, or the person searches or
# locks the screen. Unlike a game's focus this does not go through GameMode,
# which would also set the processor to its fastest governor for a film.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  focus = lib.getExe pkgs.losos-focus;
in
{
  systemd.user.services.losos-fullscreen = {
    description = "Pause background work while a window fills the screen";
    wantedBy = [ "derisk-fullscreen.target" ];
    partOf = [ "derisk-fullscreen.target" ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = "${focus} start --by fullscreen ${toString config.losos.focus.userTimers}";
      # Not ExecStop, which is left out when the window goes before the start
      # is through.
      ExecStopPost = "${focus} stop --by fullscreen";
    };
  };
}
