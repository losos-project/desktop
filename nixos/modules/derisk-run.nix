# The program that starts one of derisk's, from the copy in use:
# `derisk-run [--watch] [--as-root] PROGRAM ARGUMENT...`. For the computer
# (derisk-from-flatpak.nix) and the portal machine (guest/portal.nix).
{ lib, pkgs }:

pkgs.writeShellScript "derisk-run" ''
  exec ${lib.getExe pkgs.losos-derisk} run --image ${pkgs.derisk} "$@"
''
