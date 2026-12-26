# Leaving the Flatpak machine with a network that is not there, or goes away
# half way (flatpak-leave-machine.sh, docs/app-machines.md). The real script
# runs in the build sandbox, one sign-in after another, against stand-ins for
# libvirt and Flatpak; flatpak-leave-machine.nix has libvirt and a machine.
{ pkgs }:

let
  stand-ins = pkgs.symlinkJoin {
    name = "stand-ins";
    paths = [
      # The machine is there until it is undefined, and its archive holds
      # what is in ./machine.
      (pkgs.writeShellScriptBin "virsh" ''
        [ "$1" != -q ] || shift
        echo "$*" >> "$LAB/virsh.log"
        case $1 in
          dominfo) [ -e "$LAB/machine" ] ;;
          dumpxml) echo "<pm:template name='losos-flatpak' digest='0'/>" ;;
          domstate) echo "shut off" ;;
          domblkinfo) echo "Capacity: 1000" ;;
          vol-download) cp "$LAB/archive" "$5" ;;
          undefine) mv "$LAB/machine" "$LAB/undefined" ;;
          qemu-agent-command)
            case $3 in
              *guest-ping*) ;;
              *guest-exec-status*)
                length=$(stat -c %s "$LAB/archive" | base64)
                echo "{\"return\":{\"exited\":true,\"exitcode\":0,\"out-data\":\"$length\"}}"
                ;;
              *) echo '{"return":{"pid":1}}' ;;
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
    again=$HOME/.local/state/losos/flatpak-not-installed
    gone=$HOME/.local/state/losos/flatpak-not-on-flathub

    # A person with the machine, whose apps are One, Two and Three. Flathub no
    # longer has Three.
    begin() {
      rm -rf "$LAB" "$HOME"
      mkdir -p "$LAB/machine/.var/app/org.example.Two" "$HOME"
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
    [ -d "$LAB/machine" ]
    if grep -E '^(start|vol-create-as|undefine)' "$LAB/virsh.log"; then exit 1; fi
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
    [ -d "$LAB/undefined" ]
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
