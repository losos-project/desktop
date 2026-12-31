# App support for iOS, iPadOS, watchOS, tvOS, HomeView and macOS for Apple
# silicon (docs/apple-systems.md): Apple's systems for a person who downloads one, run
# without a virtual machine by their own units. Nothing of Apple's is in the image.
{
  lib,
  pkgs,
  ...
}:

let
  run = verb: "${lib.getExe pkgs.apple-systems} %i ${verb}";
in
{
  environment.systemPackages = [ pkgs.apple-systems ];

  systemd.user.services = {
    # Downloads a system from Apple and unpacks it, and carries on while no
    # window is open.
    "apple-system-setup@" = {
      description = "Set up %i";
      wants = [ "losos-stay-awake@apple-system-setup@%i.service" ];
      serviceConfig = {
        Type = "exec";
        ExecStart = run "prepare";
      };
    };

    # The system itself, whether or not its window is open; with none it
    # falls asleep (guest-sleep.nix).
    "apple-system@" = {
      description = "%i";
      serviceConfig = {
        Type = "exec";
        ExecStart = run "run";
        ExecStop = "-${lib.getExe pkgs.losos-guest-sleep} wake %i";
        TimeoutStopSec = 20;
      };
    };
  };
}
