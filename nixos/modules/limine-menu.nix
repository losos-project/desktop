# losos-limine-menu, which writes limine.conf from the UKIs on a disk.
# Called by limine.nix.
{
  config,
  lib,
  pkgs,
  wallpaper,
}:

let
  id = config.system.image.id;
  sb = config.system.build.secureBoot;
in
# One script in three files: limine-menu.sh reads the UKIs, then
# limine-menu-entries.sh makes the menu from them in $work, and
# limine-menu-write.sh puts that on the ESP. Each uses the variables of the
# ones before. tests/limine-menu.nix joins them the same way.
pkgs.writeShellApplication {
  name = "losos-limine-menu";
  runtimeInputs = with pkgs; [
    coreutils
    findutils
    gawk
    gnugrep
    gnused
    jq
    mtools
    util-linux
    config.systemd.package
    limine
  ];
  text = ''
    export LOSOS_ID=${lib.escapeShellArg id}
    export LOSOS_NAME=${lib.escapeShellArg config.system.nixos.distroName}
    export LOSOS_BIOS=1
    export LOSOS_SCHIZO=${(import ./schizo-host.nix { inherit config; }).flag}
    export LOSOS_LIMINE=${pkgs.limine}
    export LOSOS_WALLPAPER=${wallpaper}
    export LOSOS_LOADER=${lib.optionalString sb.enable sb.secondStage}
    ${builtins.readFile ./limine-menu.sh}
    ${builtins.readFile ./limine-menu-entries.sh}
    ${builtins.readFile ./limine-menu-write.sh}
  '';
}
