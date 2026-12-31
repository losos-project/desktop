# The kernel series that the image has (../modules/base.nix), for the VM tests
# that take only some of its modules. They would run on the channel's default
# otherwise, which is often a series behind: there the terminal's container
# started, and on an installed system it did not.
{ lib, pkgs, ... }:
{
  # Below the mkDefault of base.nix, for a test that takes that too.
  boot.kernelPackages = lib.mkOverride 1100 pkgs.linuxPackages_latest;
}
