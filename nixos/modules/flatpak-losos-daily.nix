# What flatpak-losos.nix does once a day, besides at every start: it removes
# the runtimes no app uses, and updates derisk's Flatpaks, so that a fix
# reaches a computer that stays on.
{ config, lib, ... }:

let
  cfg = config.losos.flatpak;
  daily = {
    wantedBy = [ "timers.target" ];
    timerConfig = {
      OnCalendar = "daily";
      RandomizedDelaySec = "6h";
      Persistent = true;
    };
  };
in
{
  config = lib.mkIf (cfg.url != null) {
    systemd.timers.flatpak-losos-clean = daily;
    systemd.timers.flatpak-losos-install = lib.mkIf (cfg.apps != [ ]) daily;
  };
}
