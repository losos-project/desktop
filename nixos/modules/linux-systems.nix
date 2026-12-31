# App support for Ubuntu and Fedora (docs/linux-apps.md): each a virtual
# machine of the person who sets it up, which their own units run. Nothing of
# either is in the image.
{
  lib,
  pkgs,
  ...
}:

let
  run = verb: "${lib.getExe pkgs.linux-systems} %i ${verb}";
in
{
  environment.systemPackages = [ pkgs.linux-systems ];

  systemd.user.services = {
    # Downloads a system and gets its machine ready, and carries on while no
    # window is open.
    "linux-system-setup@" = {
      description = "Set up %i";
      wants = [ "losos-stay-awake@linux-system-setup@%i.service" ];
      serviceConfig = {
        Type = "exec";
        ExecStart = run "prepare";
      };
    };

    # The machine, whether or not an app of its is open; with none it falls
    # asleep (guest-sleep.nix). Stopping the unit, as logging out does, shuts it down properly.
    "linux-system@" = {
      description = "%i";
      serviceConfig = {
        Type = "exec";
        ExecStart = run "run";
        ExecStop = [
          "-${lib.getExe pkgs.losos-guest-sleep} wake %i"
          (run "power-off")
        ];
        TimeoutStopSec = 90;
      };
    };
  };
}
