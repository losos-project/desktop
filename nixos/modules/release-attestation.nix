# GitHub's attestation of each release: its signed word that this repository
# published these very files as a release that nobody can change any more
# (docs/releases.md, "Attestations"). It comes on top of the update key's and
# the release key's signatures (release-key.nix), so somebody who has both of
# those keys still has to publish through this repository, where it shows.
#
# It is checked where the release key's signature is: by update-source.nix on
# an installed system, and by the installers. A release without it is not
# installed.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.losos.release;
  policy = cfg.attestation;
  repository = toString cfg.repository;
in
{
  options.losos = {
    release.attestation = {
      repositoryId = mkOption {
        type = types.nullOr types.str;
        # A fork's releases have one only once its owner turns on immutable
        # releases, and it would otherwise never update.
        default = if repository == "losos-project/desktop" then "1375977113" else null;
        defaultText = lib.literalMD "LosOS Desktop's, and `null` for any other `losos.release.repository`";
        example = "1375977113";
        description = ''
          The number GitHub knows `losos.release.repository` by, which a new
          name does not change (`gh api repos/OWNER/NAME --jq .id`). Releases
          that GitHub does not attest to be this repository's are then not
          installed. `null` leaves the check out. The repository needs
          immutable releases turned on, and the image the release key
          (`losos.update.releaseSigned`), which makes the manifest be read at all.
        '';
      };

      addresses = mkOption {
        type = types.listOf types.str;
        default =
          lib.optional (
            config.losos.docs.url != null
          ) "${config.losos.docs.url}/updates/attestations/{digest}.json"
          ++ [
            "https://api.github.com/repos/${repository}/attestations/sha256:{digest}?predicate_type=release"
          ];
        defaultText = lib.literalMD "the documentation site (website/release-attestation.js), then GitHub";
        description = ''
          Where the attestation is asked for, in this order, with `{digest}`
          where the SHA-256 of the release's `SHA256SUMS` goes. GitHub answers
          60 questions an hour from one address, hence the site before it.
        '';
      };

      roots = mkOption {
        type = types.path;
        default = ../keys/attestation-root.pem;
        description = "The certificate authority that GitHub's attestations lead to, in PEM.";
      };

      certificates = mkOption {
        type = types.path;
        default = ../keys/attestation-certificates.pem;
        description = ''
          GitHub's certificates below `roots`, in PEM, for when the site,
          which has the newest, cannot be reached. They are not trusted.
          tools/attestation-certificates.ts renews them every week.
        '';
      };

      signer = mkOption {
        type = types.str;
        default = "https://dotcom.releases.github.com";
        description = "The address in the certificate that signs releases' attestations.";
      };

      kind = mkOption {
        type = types.str;
        default = "https://in-toto.io/attestation/release/";
        description = "What the type of a release's attestation starts with. Its version follows.";
      };

      manifest = mkOption {
        type = types.str;
        default = "SHA256SUMS-${config.losos.arch.name}";
        defaultText = lib.literalMD "`SHA256SUMS-<arch>`";
        description = "The name a release has its `SHA256SUMS` under.";
      };
    };

    update.releaseAttested = mkOption {
      type = types.nullOr types.package;
      readOnly = true;
      default =
        if policy.repositoryId == null || config.losos.update.releaseSigned == null then
          null
        else
          pkgs.callPackage ../pkgs/losos-release-attested.nix { inherit policy; };
      defaultText = lib.literalMD "`losos-release-attested` with `losos.release.attestation`, or `null` without a `repositoryId` or a release key";
      description = "The program that checks a manifest's attestation.";
    };
  };
}
