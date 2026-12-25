# Succeeds when the disk named $1, without /dev/, holds the mounted root,
# or /persist under a tmpfs root (losos.storage.stateless). udev runs it
# from the main system's coldplug, after the initrd mounted both, so it
# never asks before they are known.
#
# Called by disk.nix's udev rules.
{ lib, pkgs }:

pkgs.writeScript "losos-beside-root" ''
  #!/bin/sh
  PATH=${lib.makeBinPath [ pkgs.util-linux ]}
  root=$(findmnt --noheadings --output SOURCE --nofsroot /persist || findmnt --noheadings --output SOURCE --nofsroot /) || exit 1
  target=$1
  devices=$(lsblk --inverse --list --noheadings --output NAME "$root") || exit 1
  [ -n "$devices" ] || exit 1
  for root_disk in $devices; do :; done
  [ "$root_disk" = "$target" ]
''
