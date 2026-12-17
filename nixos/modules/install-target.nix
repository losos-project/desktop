# The machine's own settings, written by the installer to
# /etc/nixos/install-target.nix: its drives, firmware mode, unlock mode and
# swap size (losos.storage). The file is not in the flake's tree, so it is
# read by its absolute path, which only an impure evaluation can do; a pure
# one (CI, `nix flake check`) sees no file and the defaults, as LosOS's
# modules/install-target.nix works.
{ lib, ... }:

let
  file = /etc/nixos/install-target.nix;
in
{
  imports = lib.optional (builtins.pathExists file) file;
}
