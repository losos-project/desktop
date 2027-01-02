# How releases reach this OS: the cadence that a build follows, the
# repository that its releases come from, and where updates are read from
# and verified against.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
in
{
  options.losos = {
    channel = mkOption {
      type = types.enum config.losos.channels;
      default = "nightly";
      description = ''
        The release cadence this build is for, and so the one a system
        installed from it follows until someone picks a faster one in Settings,
        System (update-source.nix). `nightly` is every CI run on main; a
        weekly, monthly or yearly release is CI built again from the newest
        nightly's commit for that cadence (docs/releases.md). CI moves the
        channel's tag in GHCR to each release of it, and proxy/ serves that
        tag at `/updates/<channel>/`; the documentation site lists the
        channel's newest GitHub release at `updates/<channel>/<arch>/index`.
        nixos/desktop.nix sets it from `LOSOS_CHANNEL`.
      '';
    };

    channels = mkOption {
      type = types.listOf (types.strMatching "[a-z][a-z0-9-]*");
      default = [
        "nightly"
        "weekly"
        "monthly"
        "yearly"
      ];
      description = ''
        Every release cadence, fastest first: the prefix of its releases'
        tags, which is how website/release-index.js and
        .github/workflows/cadence.yml tell them apart. A system can move to a
        cadence before its own in this list (update-followed.nix).
      '';
    };

    release.repository = mkOption {
      type = types.nullOr types.str;
      default = "losos-project/desktop";
      example = "someone/desktop";
      description = ''
        The GitHub repository, `owner/name`, whose release of this version
        the installer ISO installs (docs/releases.md). The flake sets it from
        GITHUB_REPOSITORY, so a fork's CI builds ISOs that read the fork's
        releases. `null` installs the channel's newest release instead.
      '';
    };

    update = {
      baseUrl = mkOption {
        type = types.str;
        default = "http://127.0.0.1:8485/";
        description = ''
          Where systemd-sysupdate looks for SHA256SUMS and the artifacts it
          lists. Must end in a slash: sysupdate appends file names to it.

          The default is losos-update-source on this machine
          (update-source.nix), which serves the channel's newest GitHub
          release from `losos.update.index`. The flake sets it to the
          proxy's `/updates/<channel>/<arch>/` instead when
          LOSOS_PROXY_URL is set.
        '';
      };

      index = mkOption {
        type = types.nullOr types.str;
        default =
          if config.losos.docs.url == null then
            null
          else
            "${config.losos.docs.url}/updates/{channel}/${config.losos.arch.name}/index";
        defaultText = lib.literalExpression ''"''${config.losos.docs.url}/updates/{channel}/<arch>/index"'';
        description = ''
          Each channel's index on the documentation site
          (website/release-index.js): which GitHub release assets make up
          each file of its newest release, with `{channel}` where the
          channel's name goes. losos-update-source reads the one of the
          channel the machine follows when `baseUrl` is its own address.
        '';
      };

      list = mkOption {
        type = types.nullOr types.str;
        default = lib.trim (builtins.readFile ./release-list.txt);
        defaultText = lib.literalMD "the address in `nixos/modules/release-list.txt`";
        description = ''
          The list of signed releases (docs/releases.md), which
          losos-update-source asks beside `index`, and takes the newer of the
          two releases. `null` asks the documentation site alone.
        '';
      };

      pubring = mkOption {
        type = types.path;
        # The release key's public half is committed armored, so a change to
        # it reads as text in review. gpg's --keyring, which systemd-pull
        # verifies with, takes only binary keys, hence the export.
        #
        # update-signing-next.asc is there only while the key is being
        # replaced (docs/binary-cache.md, "Replacing the update key"): the
        # releases signed by the old key carry the new one too, so a machine
        # that installed one of them takes the first release the new key
        # signs. gpg --import fails the build on a file that is not a key.
        default =
          let
            keys = [
              ../keys/update-signing.asc
            ]
            ++ lib.optional (builtins.pathExists ../keys/update-signing-next.asc) ../keys/update-signing-next.asc;
          in
          pkgs.runCommand "import-pubring.gpg" { nativeBuildInputs = [ pkgs.buildPackages.gnupg ]; } ''
            export GNUPGHOME=$(mktemp -d)
            gpg --batch --import ${lib.escapeShellArgs keys}
            gpg --batch --export > $out
          '';
        defaultText = lib.literalMD "`nixos/keys/update-signing.asc`, and `nixos/keys/update-signing-next.asc` while there is one";
        description = ''
          The GPG public keyring SHA256SUMS.gpg is verified against. CI signs
          each release's SHA256SUMS with the secret half (docs/binary-cache.md says how the two are made).
        '';
      };
    };
  };
}
