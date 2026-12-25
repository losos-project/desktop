# The release key: an Ed25519 signature on each release's SHA256SUMS, beside
# the GPG one, so that whoever gets hold of one of the two keys still cannot
# make a machine install what they put on GitHub.
#
# sysupdate knows only the GPG signature (update.nix). This one is checked by
# what hands sysupdate its files: update-source.nix on an installed system
# and the installers. LosOS signs its own releases the same way.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.losos.update;
in
{
  options.losos.update = {
    releaseKeys = mkOption {
      type = types.listOf types.path;
      # release-signing-next.pem is there only while the key is being
      # replaced, as update-signing-next.asc is for the GPG key
      # (release-options.nix).
      default = lib.filter builtins.pathExists [
        ../keys/release-signing.pem
        ../keys/release-signing-next.pem
      ];
      defaultText = lib.literalMD "`nixos/keys/release-signing.pem` and `nixos/keys/release-signing-next.pem`, those that are there";
      description = ''
        The Ed25519 public keys, in PEM, a release's `SHA256SUMS.sig` may be
        signed with. With none, releases are checked against
        `losos.update.pubring` alone. docs/provisioning/release-key/ says how
        the key is made.
      '';
    };

    releaseSigned = mkOption {
      type = types.nullOr types.package;
      readOnly = true;
      default =
        if cfg.releaseKeys == [ ] then
          null
        else
          pkgs.callPackage ../pkgs/losos-release-signed.nix { keys = cfg.releaseKeys; };
      defaultText = lib.literalMD "`losos-release-signed` with `releaseKeys`, or `null` without any";
      description = "The program that checks a manifest against `releaseKeys`.";
    };
  };
}
