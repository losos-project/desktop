# Leaving the Flatpak machine with a network that is not there, or goes away
# half way (flatpak-leave-machine.sh, docs/app-machines.md). The real script
# runs in the build sandbox, one sign-in after another, against stand-ins for
# the machines' keeper and Flatpak; flatpak-leave-machine.nix has a machine.
{ pkgs }:

let
  stand-ins = pkgs.symlinkJoin {
    name = "stand-ins";
    paths = [
      # The machine is there until it is removed. Its agent hands over
      # ./archive a thousand bytes at a time, the next once these are gone.
      (pkgs.writeShellScriptBin "busctl" ''
        until [ "$1" = org.losos.Machines ]; do shift; done
        shift 3
        echo "$*" >> "$LAB/asked"
        answer() { jq -nc --arg answer "$1" '{type: "s", data: [$answer]}'; }
        case $1 in
          Remove) rm -r "$LOSOS_MACHINES/$3" ;;
          Agent)
            case $4 in
              *guest-exec-status*)
                if [ -s "$LAB/left" ]; then
                  answer '{"return":{"exited":false}}'
                else
                  answer '{"return":{"exited":true,"exitcode":0}}'
                fi
                ;;
              *guest-exec*)
                cp "$LAB/archive" "$LAB/left"
                answer '{"return":{"pid":1}}'
                ;;
              *guest-file-open*'"mode":"w"'*)
                tail -c +1001 "$LAB/left" > "$LAB/left.new"
                mv "$LAB/left.new" "$LAB/left"
                answer '{"return":1000}'
                ;;
              *guest-file-open*) answer '{"return":1001}' ;;
              *guest-file-read*)
                piece=$(head -c 1000 "$LAB/left" | base64 -w0)
                answer "{\"return\":{\"buf-b64\":\"$piece\"}}"
                ;;
              *) answer '{"return":{}}' ;;
            esac
            ;;
        esac
      '')
      # ./flathub lists its apps, and is not there without a network. An app
      # named in ./cut takes the network with it.
      (pkgs.writeShellScriptBin "flatpak" ''
        id="''${@: -1}"
        case $1 in
          remotes) [ -e "$LAB/disabled" ] || echo flathub ;;
          remote-ls) cat "$LAB/flathub" ;;
          info) grep -qx "$id" "$LAB/installed" ;;
          install)
            echo "$id" >> "$LAB/tried"
            if grep -qx "$id" "$LAB/cut"; then mv "$LAB/flathub" "$LAB/away"; fi
            grep -qx "$id" "$LAB/flathub" && echo "$id" >> "$LAB/installed"
            ;;
        esac
      '')
      (pkgs.writeShellScriptBin "sleep" "")
      (pkgs.writeShellScriptBin "losos-flatpak-leave-archive" (
        "set -euo pipefail\n" + builtins.readFile ../modules/flatpak-leave-archive.sh
      ))
    ];
  };
in
pkgs.runCommand "flatpak-leave-offline-check"
  {
    nativeBuildInputs = [
      stand-ins
      pkgs.jq
    ];
  }
  ''
    export LAB=$PWD/lab HOME=$PWD/home
    export LOSOS_MACHINES=$LAB/definitions
    again=$HOME/.local/state/losos/flatpak-not-installed
    gone=$HOME/.local/state/losos/flatpak-not-on-flathub

    # A person with the machine, whose apps are One, Two and Three. Flathub no
    # longer has Three.
    begin() {
      rm -rf "$LAB" "$HOME"
      mkdir -p "$LAB/machine/.var/app/org.example.Two" "$LOSOS_MACHINES/flatpak" "$HOME"
      echo "<pm:template name='losos-flatpak' digest='0'/>" > "$LOSOS_MACHINES/flatpak/machine.xml"
      printf 'org.example.%s\n' One Two Three > "$LAB/machine/.losos-apps"
      echo kept > "$LAB/machine/.var/app/org.example.Two/data"
      tar -C "$LAB/machine" -cf "$LAB/archive" .
      printf 'org.example.%s\n' One Two Four > "$LAB/flathub"
      touch "$LAB/installed" "$LAB/cut" "$LAB/tried"
    }
    signs_in() {
      status=0
      bash -euo pipefail ${../modules/flatpak-leave-machine.sh} || status=$?
      [ "$status" = "$1" ] || { echo "exit status $status, not $1: $2" >&2; exit 1; }
    }
    # holds FILE [APP...]: exactly these, or no file.
    holds() {
      local file=$1
      shift
      if [ $# = 0 ]; then [ ! -e "$file" ]; else printf 'org.example.%s\n' "$@" | cmp - "$file"; fi
    }

    begin
    mv "$LAB/flathub" "$LAB/away"
    signs_in 75 "without a network"
    [ -e "$LOSOS_MACHINES/flatpak" ]
    [ ! -e "$LAB/asked" ]
    holds "$again"
    mv "$LAB/away" "$LAB/flathub"
    signs_in 0 "with it back"
    holds "$LAB/installed" One Two
    holds "$again"
    holds "$gone" Three
    grep -qx kept "$HOME/.var/app/org.example.Two/data"

    begin
    echo org.example.Three > "$LAB/cut"
    signs_in 0 "the network goes away after One"
    [ ! -e "$LOSOS_MACHINES/flatpak" ]
    grep -qx kept "$HOME/.var/app/org.example.Two/data"
    holds "$LAB/installed" One
    holds "$again" Two
    rm "$LAB/tried"
    signs_in 75 "the machine gone, and no network yet"
    [ ! -e "$LAB/tried" ]
    holds "$again" Two
    mv "$LAB/away" "$LAB/flathub"
    : > "$LAB/cut"
    # As an earlier version wrote it, a line for every time.
    printf 'org.example.%s\n' Two Three Two One > "$again"
    signs_in 0 "the network back"
    holds "$LAB/installed" One Two
    holds "$LAB/tried" Three Two
    holds "$again"
    holds "$gone" Three
    signs_in 0 "nothing left to do"
    holds "$LAB/tried" Three Two

    # Nobody waits for a Flathub that was disabled: the data comes over, and
    # the apps once it is enabled.
    begin
    touch "$LAB/disabled"
    mv "$LAB/flathub" "$LAB/away"
    signs_in 0 "Flathub disabled"
    grep -qx kept "$HOME/.var/app/org.example.Two/data"
    holds "$again" One Three Two
    signs_in 0 "still disabled"
    holds "$again" One Three Two
    rm "$LAB/disabled"
    mv "$LAB/away" "$LAB/flathub"
    signs_in 0 "enabled again"
    holds "$again"
    holds "$LAB/installed" One Two

    touch $out
  ''
