# Sleep for Windows, macOS, Android, Ubuntu, Fedora, PureDarwin and Apple's
# other systems (docs/guest-sleep.md): one that nobody has used for five
# minutes gives its memory back to this PC.
{ lib, pkgs, ... }:

let
  # Those that are units of their own and can be frozen. Only `guest` is, which
  # leaves out what systemd runs to stop one (src/app-support-common/src/cgroup.rs).
  frozen = lib.genAttrs [ "linux-system@" "apple-system@" "puredarwin" ] (_: {
    serviceConfig = {
      Delegate = true;
      DelegateSubgroup = "guest";
    };
  });
in
{
  # The app supports' launchers find it by its name.
  environment.systemPackages = [ pkgs.losos-guest-sleep ];

  # Each person's own, as their systems are. It lives as long as those can,
  # which is longer than the desktop.
  systemd.user.services = frozen // {
    losos-guest-sleep = {
      description = "Put systems that nobody uses to sleep";
      wantedBy = [ "default.target" ];
      # Nobody else has any.
      unitConfig.ConditionUser = "!@system";
      # Podman, systemctl and the app supports come from the user manager's
      # PATH, which NixOS's default one for a unit would hide.
      enableDefaultPath = false;
      serviceConfig = {
        Type = "exec";
        ExecStart = "${lib.getExe pkgs.losos-guest-sleep} watch";
        # A system that is frozen cannot shut down, which each does as its
        # person signs out.
        ExecStopPost = "${lib.getExe pkgs.losos-guest-sleep} wake";
        Restart = "on-failure";
        RestartSec = 10;
      };
    };
  };
}
