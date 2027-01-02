# Which channel update-source.nix serves is the machine's to choose, not the image's:
# the image names the cadence it was built for, and Settings, System can
# pick another (nightly, weekly, monthly, yearly), which
# losos-update-channel writes to /var/lib/losos/update-channel as root. The
# socket's script reads that file for each request too, so a new choice holds from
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
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.services.losos-update-source;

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
in
{
  options.services.losos-update-source = {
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
  };
}
