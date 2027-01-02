# The timers that focus mode stops (focus.nix).
{ config, lib, ... }:

{
  # Stopped for the duration and started again after: the timers of the
  # work above, since systemd refuses to start a unit in a frozen slice
  # and a run due mid-game would fail, and of work that is not frozen: the
  # PC's and the apps' updates, which finish once they have begun. A timer
  # started again fires at once when it counts from its last run or is
  # Persistent, as the updates', backups' and ad-block lists' are. One a
  # build lacks is not running, and so is left alone.
  options.losos.focus = {
    systemTimers = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      description = "Timers of the system's that wait while focus is on.";
    };
    userTimers = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      description = "Timers of each person's that wait while focus is on.";
    };
  };

  config.losos.focus = {
    systemTimers = [
      "systemd-sysupdate.timer"
      "systemd-sysupdate-update.timer"
      "losos-adblock-update.timer"
      "losos-catalogues.timer"
      "losos-eid-fetch.timer"
      "losos-notch.timer"
      "flatpak-app-results.timer"
      "flatpak-flathub-catalogue.timer"
      "flatpak-flatpark-catalogue.timer"
      "flatpak-losos-clean.timer"
      "fwupd-refresh.timer"
      "logrotate.timer"
      "fstrim.timer"
      "podman-prune.timer"
    ]
    ++ map (remote: "flatpak-${remote}-install.timer") (
      lib.attrNames (config.losos.flatpak.apps or { })
    );
    userTimers = [
      "losos-backup.timer"
      "losos-ping.timer"
      # systemd's own, whose service is in background.slice already.
      "systemd-tmpfiles-clean.timer"
    ];
  };
}
