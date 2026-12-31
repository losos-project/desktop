# The handful of settings that differ between one build of this OS and
# another, so `nix eval .#nixosConfigurations.<name>.config.losos` says which
# values a build was given.
{
  config,
  lib,
  ...
}:

let
  inherit (lib) mkOption types;
in
{
  imports = [ ./release-options.nix ];

  options.losos = {
    version = mkOption {
      type = types.strMatching "[0-9][0-9A-Za-z.~^-]*";
      example = "20260930.162538";
      description = ''
        The release version. It is baked into the image in three places that
        systemd-sysupdate reads back: the UKI's file name on the ESP, the
        partition label of the /usr and /usr-verity partitions, and
        IMAGE_VERSION in os-release. sysupdate orders versions with
        strverscmp(3), so a later build must compare greater.

        The flake sets it from the commit date, which is monotonic along a
        branch. It is not left at a constant default because the failure a
        constant produces is silent: every update would carry the same version
        as the running system, and sysupdate would never install one.
      '';
    };

    ping = {
      url = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = "https://losos-desktop-proxy.onrender.com/ping";
        description = ''
          Where the pings of people who turned them on go: the proxy's
          `/ping` (proxy/). The flake sets it from LOSOS_PING_URL, or from
          LOSOS_PROXY_URL when only that is set; with neither, nobody can be
          counted. Setting it turns the pings on for nobody: that is
          `privacy.ping = true`, in Settings, Privacy (ping.nix).
        '';
      };

      publicKey = mkOption {
        type = types.nullOr types.path;
        default = null;
        description = ''
          The public half of the key the proxy at `losos.ping.url` signs
          tokens with, as its `/ping/key` answers (docs/pings.md). Without it
          nobody can be counted.
        '';
      };
    };

    report = {
      clientId = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = "Iv23liAbCdEfGhIjKlMn";
        description = ''
          The client ID of the GitHub App that the installer and the
          desktop sign in with to report a problem as an issue: a failed
          install (docs/installer.md, "Reporting a failed install"), or a
          window, service or action that stopped responding
          (docs/reporting.md). It is not a secret: GitHub shows it on the
          sign-in page. The flake sets it from LOSOS_REPORT_CLIENT_ID, a
          repository variable in CI; with none, nothing offers a report.
        '';
      };
      repository = mkOption {
        type = types.nullOr types.str;
        default = config.losos.release.repository;
        defaultText = lib.literalExpression "config.losos.release.repository";
        description = ''
          The repository, `owner/name`, that problems are reported to, the
          one the releases come from unless set.
        '';
      };
    };

    docs.url = mkOption {
      type = types.nullOr types.str;
      # GitHub Pages serves a repository's site at /<name>/, so the site
      # moves when the repository is renamed and the old path answers 404;
      # it does not redirect. The address was written out here once, and
      # when losos-desktop became desktop every image went on asking the
      # old path for its update index: none of them could update, and no
      # ISO could install over the network. Taken from the repository the
      # releases come from, it follows a rename or a fork's CI by itself.
      default =
        let
          repository = config.losos.release.repository;
          owner = lib.toLower (builtins.head (lib.splitString "/" repository));
          name = lib.last (lib.splitString "/" repository);
        in
        if repository == null then null else "https://${owner}.github.io/${name}";
      defaultText = lib.literalExpression ''"https://<owner>.github.io/<name>", from config.losos.release.repository'';
      description = ''
        The published documentation site, where derisk's error alerts open a
        section the image's own copy lacks (docs.nix), and whose
        `updates/` holds each channel's release index (update-source.nix).
        `null` keeps the alerts to the copy on the machine and serves no
        updates from GitHub Releases.
      '';
    };

    secureBoot = {
      certificate = mkOption {
        type = types.nullOr types.path;
        # The key's public half is committed, as the update key's is, so a
        # change to it shows in review; a tree without it builds images
        # that start only with Secure Boot off.
        default = if builtins.pathExists ../keys/secure-boot.crt then ../keys/secure-boot.crt else null;
        defaultText = lib.literalMD "`nixos/keys/secure-boot.crt`, when it is there";
        description = ''
          The X.509 certificate, in PEM, of the key that signs Limine and the
          UKIs for Secure Boot (secure-boot.nix). It goes on the ESP for
          MokManager to enroll, and the firmware starts nothing it did not
          sign once that is done.
        '';
      };
      privateKey = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = null;
        description = ''
          Throwaway in-store PEM private key used only by VM tests. Release
          artifacts leave `nix build` unsigned and are signed post-build by
          `losos-desktop-sign` inside CI's `secure-boot` environment
          (docs/secure-boot.md).
        '';
      };
    };

    usrSize = mkOption {
      type = types.str;
      default = "16G";
      description = ''
        The size of each /usr slot once first boot has grown it. An update
        writes a whole new /usr into the slot not currently booted, so this
        is the ceiling on how large the Nix store of any future release may
        be; it cannot be raised later without repartitioning.
      '';
    };

    arch = mkOption {
      type = types.attrsOf types.str;
      readOnly = true;
      internal = true;
      description = "How the image spells x86_64: its files, partition types and EFI programs.";
    };
  };

  config.losos.arch = {
    name = "x86_64";
    usr = "usr-x86-64";
    usrVerity = "usr-x86-64-verity";
    root = "root-x86-64";
    # The EFI machine type, which Limine, shim and the stub are named after.
    efi = "x64";
  };
}
