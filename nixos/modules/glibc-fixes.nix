# The image's glibc, with the fixes nixpkgs' release channel does not have yet
# (nixos/pkgs/glibc-fixed.nix; docs/building.md, "glibc fixes before nixpkgs").
# The OS and the machine templates (guest/common/disk.nix) import this; the
# machines without a disk of their own run from the OS's store.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.glibcFixes;
  fixed = pkgs.callPackage ../pkgs/glibc-fixed.nix {
    glibcs = [
      pkgs.glibc
    ]
    ++ lib.optional cfg.with32Bit pkgs.pkgsi686Linux.glibc;
  };
in
{
  options.losos.glibcFixes = {
    partition = lib.mkOption {
      type = lib.types.str;
      description = "The partition of `image.repart` that holds the Nix store.";
    };
    with32Bit = lib.mkOption {
      type = lib.types.bool;
      # GameMode loads a 32-bit library into 32-bit games.
      default = config.hardware.graphics.enable32Bit || config.programs.gamemode.enable;
      defaultText = lib.literalExpression "config.hardware.graphics.enable32Bit || config.programs.gamemode.enable";
      description = "Whether the store holds a 32-bit glibc too.";
    };
  };

  config = {
    image.repart.partitions.${cfg.partition} = fixed.partition;
    # By the store paths they take, for the tests (tests/boot/glibc.nix).
    system.build.glibcFixed = fixed;
  };
}
