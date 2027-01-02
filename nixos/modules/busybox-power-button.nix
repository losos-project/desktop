# The power button of a BusyBox machine (busybox-guests.nix), for one that
# has drives or a state disk to close before its QEMU ends. The host presses
# it to stop the machine (service-machine-unit.nix) and gives it a minute.
# BusyBox's acpid hears it, which the machine's program starts
# (losos-filesd's init.rs); losos-netd hears it by itself.
{ pkgs }:
{ config, lib, ... }:

let
  # Every disk is unmounted, or made read-only where a program still uses it.
  # poweroff writes out what is left, network shares included.
  pressed = pkgs.writeScript "losos-guest-power-off" ''
    #!/bin/sh
    echo "losos-guest: shutting down" > /dev/console
    grep '^/dev/' /proc/mounts | while read -r _ place _; do
      place=$(printf '%b' "$place")
      umount "$place" 2>/dev/null || mount -o remount,ro "$place"
    done
    exec poweroff -f
  '';
in
{
  options.hearsPowerButton = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = ''
      Whether acpid, which the machine's program starts, closes the
      machine's disks and turns it off when its power button is pressed.
    '';
  };

  config = lib.mkIf config.hearsPowerButton {
    modules = [
      "button"
      "evdev"
    ];
    files."/etc/acpi/PWRF/00000080" = pressed;
  };
}
