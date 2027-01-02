# LosOS Connect (docs/moving.md): a person's files from their old computer, or
# to their new one. It is in the image rather than a Flatpak, because it is
# wanted on the first day, when no Flatpak may be installed yet.
#
# On the old computer it waits at the port that network-addresses.nix has for
# it, and only while the person has said so in its window.
{ pkgs, ... }:

{
  environment.systemPackages = [ pkgs.losos-connect ];
}
