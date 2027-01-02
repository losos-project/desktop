# The update channel, served on 127.0.0.1 from GitHub Releases.
#
# systemd-sysupdate wants one URL with a SHA256SUMS and whole files under it.
# The proxy (proxy/) was that URL, out of GHCR, and a hosted function is a
# thing whose bill or limits can stop every machine updating. A GitHub release
# holds the same files, but not under those names: the
# manifest is SHA256SUMS-x86_64, and a file of 2 GiB or more is .part-NN
# assets (docs/releases.md). GitHub Pages, which holds the documentation, can
# only serve files, so it carries an index instead: per
# channel, which assets make up which file (website/release-index.js).
#
# This socket answers sysupdate for that index, or for the list of signed
# releases when that has a newer one (update-newest.nix). Each connection is one
# instance of a short script (update-serve.nix): it reads the request line,
# looks the name up in the index and streams the asset URLs one after the
# other with curl, so a split file reaches sysupdate whole and nothing but
# the manifest is staged on disk. The index and the assets are not trusted:
# the script hands SHA256SUMS on only when the release key signed it
# (release-key.nix), and sysupdate checks SHA256SUMS.gpg against the image's
# key and every file against SHA256SUMS, as it would from any source.
# The installer reads the same index, but fetches the files with aria2 over
# many connections into a scratch partition on the target disk first
# (src/losos-installer/src/stage.rs). That is not done here: aria2 writes
# each connection's range wherever it lands, so a file cannot reach
# sysupdate as it arrives, and an installed system's free space is not a
# partition the size of a /usr to spare.
#
# The index is fetched again for every request, and a release published in
# the middle of an update can move it between SHA256SUMS and the files it
# names. Their names carry the version, so the old ones are then simply not
# found, sysupdate gives up on that attempt, and the next timer run starts
# over from the new manifest.
#
# Which channel's index it reads is the machine's to choose, not the image's:
# the image names the cadence it was built for, and Settings, System can
# pick another (nightly, weekly, monthly, yearly), which
# losos-update-channel writes to /var/lib/losos/update-channel as root. The
# script reads that file for each request too, so a new choice holds from
# the next update on. The files of every cadence's release are the same
# kind and signed by the same key, so a machine can move between them; it
# only never moves back in version, since sysupdate installs nothing older
# than what it runs. That is also why it moves to a faster cadence and not to
# a slower one: it would wait there without updates, up to a year, until that
# cadence passed the version it has. A choice slower than the image's own
# cadence counts as none.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.services.losos-update-source;

  current = cfg.followed;
  # The image's own channel and the faster ones.
  reachable = lib.take (
    1 + lib.lists.findFirstIndex (c: c == cfg.channel) 0 cfg.channels
  ) cfg.channels;
  followed = ''
    channel=${lib.escapeShellArg cfg.channel}
    if read -r chosen 2>/dev/null <${cfg.stateFile}; then
      case $chosen in
        ${lib.concatStringsSep "|" reachable}) channel=$chosen ;;
      esac
    fi
  '';

  command = import ./update-channel.nix { inherit lib pkgs current; } cfg;
  serve = import ./update-serve.nix { inherit lib pkgs current; } cfg;
in
{
  options.services.losos-update-source = {
    index = mkOption {
      type = types.nullOr types.str;
      default = null;
      example = "https://losos-project.github.io/desktop/updates/{channel}/x86_64/index";
      description = ''
        Each channel's index on the documentation site, which names the
        GitHub release assets each file is made of, with `{channel}` where
        the channel's name goes. `null` serves nothing.
      '';
    };

    list = mkOption {
      type = types.nullOr types.str;
      default = null;
      description = "`losos.update.list`, asked beside `index`. Needs `releaseSigned`.";
    };

    downloads = mkOption {
      type = types.str;
      default = "";
      description = "What each address on `list` starts with, `{channel}` being the channel's name.";
    };

    channel = mkOption {
      type = types.str;
      default = "nightly";
      description = "The channel served until someone picks another.";
    };

    channels = mkOption {
      type = types.listOf (types.strMatching "[a-z][a-z0-9-]*");
      default = [ cfg.channel ];
      description = ''
        Every channel there is, fastest first. `losos-update-channel set`
        accepts the one the machine follows and those before it.
      '';
    };

    stateFile = mkOption {
      type = types.path;
      default = "/var/lib/losos/update-channel";
      description = "Where the channel picked on this machine is kept.";
    };

    followed = mkOption {
      type = types.lines;
      readOnly = true;
      default = followed;
      defaultText = lib.literalMD "a shell script that reads `stateFile`";
      description = ''
        Shell code that sets `channel` to the channel the machine follows: the
        one losos-update-channel wrote, when this image knows it and it is not
        slower than the image's own, and the image's own otherwise. Shared by
        all that ask, so they cannot disagree.
      '';
    };

    defaultIndex = mkOption {
      type = types.nullOr types.str;
      readOnly = true;
      default =
        if cfg.index == null then null else lib.replaceStrings [ "{channel}" ] [ cfg.channel ] cfg.index;
      defaultText = lib.literalMD "`index` with `channel` filled in";
      description = ''
        The index of the image's own channel, for the installers, which
        install from it before any machine has chosen one.
      '';
    };

    releaseSigned = mkOption {
      type = types.nullOr types.package;
      default = null;
      description = ''
        The program that checks SHA256SUMS against its Ed25519 signature,
        `losos.update.releaseSigned`. `null` leaves it to sysupdate's GPG
        check alone.
      '';
    };

    port = mkOption {
      type = types.port;
      default = 8485;
      description = "The port on 127.0.0.1 sysupdate fetches the channel from.";
    };
  };

  config = lib.mkIf (cfg.index != null) {
    environment.systemPackages = [ command ];

    systemd.services."losos-update-channel@" = {
      description = "Follow the %i update channel";
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${lib.getExe command} set %i";
      };
    };

    systemd.sockets.losos-update-source = {
      description = "LosOS update channel from GitHub Releases";
      wantedBy = [ "sockets.target" ];
      # Loopback only: it serves public files, but to this machine.
      listenStreams = [ "127.0.0.1:${toString cfg.port}" ];
      socketConfig.Accept = true;
    };

    systemd.services."losos-update-source@" = {
      description = "LosOS update channel request";
      serviceConfig = {
        ExecStart = lib.getExe serve;
        StandardInput = "socket";
        StandardOutput = "socket";
        StandardError = "journal";
        DynamicUser = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        PrivateTmp = true;
        PrivateDevices = true;
        NoNewPrivileges = true;
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_UNIX"
        ];
        CapabilityBoundingSet = "";
        SystemCallFilter = [ "@system-service" ];
        # A file of several GiB at a slow connection's pace.
        RuntimeMaxSec = "12h";
      };
    };
  };
}
