# The program update-confirmed.nix runs. `followed` sets `channel` to the one the
# machine follows, and `labels` is a command that prints the partitions' labels,
# which name the version in each /usr slot.
#
# With `once` it checks a single time, for the test.
{ lib, pkgs }:
{
  followed,
  labels,
  index,
  releaseSigned,
  version,
  id,
  days,
}:

pkgs.writeShellApplication {
  name = "losos-update-confirmed";
  runtimeInputs = with pkgs; [
    coreutils
    curl
    gnused
    systemd
  ];
  text = ''
    state=''${STATE_DIRECTORY:?}
    version=${lib.escapeShellArg version}
    # Not in /tmp: systemd keeps it from a user of the service's own where the
    # service starts this early (DefaultDependencies=no).
    work=''${RUNTIME_DIRECTORY:?}

    newest_of() { printf '%s\n' "$@" | sort --version-sort | tail -n 1; }
    keep() { printf '%s\n' "$2" > "$state/$1.new" && mv "$state/$1.new" "$state/$1"; }
    kept() { if [ -f "$state/$1" ]; then cat "$state/$1"; fi; }
    tell() {
      echo "$1"
      if [ -n "''${NOTIFY_SOCKET-}" ]; then systemd-notify --status="$1"; fi
    }
    fetch() {
      curl --silent --show-error --fail --location --proto '=https' --globoff \
        --retry 3 --max-time 60 --max-filesize 65536 --output "$2" --url "$1"
    }

    # Whether the release key signed, for the channel followed, that no version
    # is newer than what is installed here. An update that waits for a restart
    # is installed.
    confirm() {
      local url slots installed newest signed
      ${followed}
      url=${lib.escapeShellArg index}
      url=''${url//\{channel\}/$channel}
      url=''${url%/*}/newest
      fetch "$url" "$work/newest" && fetch "$url.sig" "$work/newest.sig" || return 1
      ${lib.getExe releaseSigned} "$work/newest" "$work/newest.sig" || return 1
      { read -r what && read -r of && read -r newest && read -r signed; } < "$work/newest" || return 1
      if [ "$what" != "losos-desktop newest" ] || [ "$of" != "channel $channel" ]; then
        echo "The site's answer is not about the channel $channel." >&2
        return 1
      fi
      newest=''${newest#version } signed=''${signed#signed }
      mapfile -t slots < <(${labels} | sed -n ${lib.escapeShellArg "s/^${id}_//p"})
      installed=$(newest_of "$version" "''${slots[@]}")
      if [ "$(newest_of "$installed" "$newest")" != "$installed" ]; then
        echo "Version $newest is out, and the newest one here is $installed." >&2
        return 1
      fi
      # An old answer sent again does not count as a new one.
      [ "$signed" -le "$(since)" ] || keep confirmed "$signed"
    }

    # When this machine was last known to have the newest version. Until the
    # first answer that is when its own was made, which its name says.
    since() {
      local made=0 confirmed
      if [[ $version =~ ^([0-9]{8})\.([0-9]{2})([0-9]{2})([0-9]{2})$ ]]; then
        made=$(date --utc --date="''${BASH_REMATCH[1]} ''${BASH_REMATCH[2]}:''${BASH_REMATCH[3]}:''${BASH_REMATCH[4]}" +%s)
      fi
      confirmed=$(kept confirmed)
      confirmed=''${confirmed:-0}
      echo $((confirmed > made ? confirmed : made))
    }

    # Checks, says what came of it, and sets how long until the next time.
    check() {
      local last started
      pause=6h
      confirm || pause=15m
      last=$(since)
      started=$(kept started)
      if [ "$(newest_of "$version" "$started")" != "$version" ]; then
        tell "Older than version $started, which has run here."
        return
      fi
      [ "$started" = "$version" ] || keep started "$version"
      if [ $(($(date +%s) - last)) -gt $((${toString days} * 86400)) ]; then
        tell "Not confirmed to be the newest since $(date --date="@$last" +%F)."
      else
        tell "Known to be the newest on $(date --date="@$last" +%F)."
      fi
    }

    check
    while [ "''${1-}" != once ]; do
      sleep "$pause"
      check
    done
  '';
}
