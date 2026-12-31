# The pings, which are off until a person turns them on (docs/pings.md).
#
# Every few hours each signed-in user's systemd user manager runs losos-ping
# (src/losos-ping), which looks for `privacy.ping = true` in derisk's settings,
# the switch on the Privacy page. Without it nothing is sent. With it, a run
# either gets tokens for the next days or sends PING with today's, and once
# that is done a run does nothing until the next day.
#
# Systems from before this sent an id for everybody. losos-ping deletes the
# secret it was made from, and takes no notice of the switch of that time,
# which was on from the start.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.ping;
in
{
  config = lib.mkIf (cfg.url != null && cfg.publicKey != null) {
    systemd.user.services.losos-ping = {
      description = "Count this computer, if its person turned that on";
      # The login screen's own user, and any other system account that
      # gets a user manager, is not a person.
      unitConfig.ConditionUser = "!@system";
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${lib.getExe pkgs.losos-ping} ${lib.escapeShellArg cfg.url} ${cfg.publicKey}";
        # Waits while focus mode is on (focus.nix).
        Slice = "background.slice";
      };
    };

    systemd.user.timers.losos-ping = {
      description = "Count this computer once a day, if its person turned that on";
      wantedBy = [ "timers.target" ];
      timerConfig = {
        # At times that say little about when the computer is used, and never
        # two runs close together: getting tokens and sending one should not
        # look like one computer's doing.
        OnStartupSec = "5min";
        OnUnitInactiveSec = "3h";
        RandomizedDelaySec = "3h";
      };
    };
  };
}
