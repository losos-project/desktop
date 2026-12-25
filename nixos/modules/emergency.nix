# The text screens a start that fails stops at: emergency and rescue mode.
#
# NixOS ends the splash before them without the "-" that systemd's own units
# have. With no Plymouth running that fails, and the shell with it: a person
# who pressed Enter at the first screen, to go on starting, got a black one
# with no prompt instead of a second.
{ config, lib, ... }:

let
  endSplash = lib.mkForce [
    ""
    "-${lib.getExe' config.boot.plymouth.package "plymouth"} quit --wait"
  ];
in
{
  systemd.services.emergency.serviceConfig.ExecStartPre = endSplash;
  systemd.services.rescue.serviceConfig.ExecStartPre = endSplash;
  boot.initrd.systemd.services.emergency.serviceConfig.ExecStartPre = endSplash;
  boot.initrd.systemd.services.rescue.serviceConfig.ExecStartPre = endSplash;
}
