# The losos-update-channel command, for update-source.nix. `current` sets
# `channel` to the one the machine follows; `cfg` is
# services.losos-update-source.
#
# Which channel this machine updates from, or with `set`, a faster one, which
# polkit asks an administrator for.
{
  lib,
  pkgs,
  current,
}:
cfg:

pkgs.writeShellApplication {
  name = "losos-update-channel";
  text = ''
    ${current}
    case ''${1-} in
      "")
        echo "$channel"
        ;;
      set)
        new=''${2-}
        channels=${lib.escapeShellArg " ${toString cfg.channels} "}
        # Fastest first, so the slower ones come after the one it follows.
        case "''${channels%%" $channel "*} $channel " in
          *" $new "*) ;;
          *)
            case "$channels" in
              *" $new "*)
                echo "losos-update-channel: this system follows $channel releases and cannot go back to the slower $new ones; installing LosOS again can" >&2
                ;;
              *) echo "losos-update-channel: '$new' is not a channel; one of:$channels" >&2 ;;
            esac
            exit 2
            ;;
        esac
        # The unit runs this as root, for Settings too.
        [ "$(id -u)" = 0 ] || exec losos-system start "losos-update-channel@$new.service"
        mkdir -p "$(dirname ${cfg.stateFile})"
        # Written beside and renamed, so a reader never sees half a name.
        echo "$new" > ${cfg.stateFile}.new
        mv ${cfg.stateFile}.new ${cfg.stateFile}
        echo "$new"
        ;;
      *)
        echo "usage: losos-update-channel [set ${lib.concatStringsSep "|" cfg.channels}]" >&2
        exit 2
        ;;
    esac
  '';
}
