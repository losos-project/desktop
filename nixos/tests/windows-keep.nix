# A Windows that is installed is kept (windows-app-support-keep.nix): the
# setup and the launcher as the image has them, with stand-ins for Podman,
# Windows and dockur, which need KVM and Microsoft's download.
#
# The stand-in for dockur does what the real one does to its storage as its
# container starts: with no `windows.boot` it deletes the disk.
{ pkgs }:

let
  stub = name: text: pkgs.writeShellScriptBin name text;
  podman = stub "podman" ''
    case "$1 $2" in
      "ps --all") echo Windows ;;
      "inspect --format") cat "$HOME/container" 2> /dev/null ;;
      "container rm") rm "$HOME/container" ;;
    esac
  '';
  close = pkgs.callPackage ../pkgs/container-close.nix {
    podman-compose = stub "podman-compose" "echo \"$*\" > \"$HOME/made\"";
  };
  windows-app-support = pkgs.callPackage ../pkgs/windows-app-support.nix {
    inherit podman;
    losos-app-support = stub "losos-app-support" ''
      case $2 in
        ready | wait) test -e "$HOME/up" ;;
        setup) [ -e "$HOME/stopped" ] || dockur-starts ;;
        start) dockur-starts && windows-app-support-setup ;;
      esac
    '';
    systemd = stub "systemctl" ''
      # Stop ends the unit, and with it the wait for it, without an error.
      case "$*" in *" start "*) [ -e "$HOME/stopped" ] || windows-app-support-setup ;; esac
    '';
    losos-guest-sleep = stub "losos-guest-sleep" "true";
    app-windows = stub "app-windows" "true";
    windows-app-server =
      pkgs.runCommand "server" { }
        "mkdir -p $out/bin; touch $out/bin/s.exe $out/bin/s.dll";
    windows-card-guest = pkgs.emptyDirectory;
    libnotify = stub "notify-send" "true";
    podman-compose = stub "podman-compose" "exit 1";
    losos-container-close = close;
    losos-container-pull = stub "losos-container-pull" "exit 1";
    losos-container-download = pkgs.emptyFile;
  };
  dockur-starts = stub "dockur-starts" ''
    cd "$HOME/.local/share/windows-app-support"
    [ -e windows.boot ] || rm -f data.*
    touch "$HOME/up"
  '';
in
pkgs.runCommand "losos-windows-keep"
  {
    nativeBuildInputs = [
      windows-app-support
      windows-app-support.keep
      dockur-starts
      close
      podman
      pkgs.jq
    ];
  }
  ''
    # A Windows as dockur leaves it until its first orderly stop. $2 is how
    # old the app grid's entries for its apps are, if it has any.
    windows() {
      export HOME=$PWD/$1
      storage=$HOME/.local/share/windows-app-support
      applications=$HOME/.local/share/applications
      mkdir -p "$storage" "$applications"
      echo win11x64.iso > "$storage/windows.base"
      touch "$storage"/{data.img,windows.rom,win11x64.iso,setup.img,custom.iso}
      [ -z "''${2:-}" ] || touch --date "$2" "$applications/windows.notepad.desktop"
    }
    files() {
      ls "$storage" | xargs
    }
    is() {
      [ "$1" = "$2" ] || { echo "$1, not $2" >&2; exit 1; }
    }
    kept="custom.iso data.img windows.base windows.boot windows.rom"

    # Its server answers for the first time; the installation media go.
    windows first
    touch "$HOME/up"
    windows-app-support-setup
    is "$(files)" "$kept"
    # Killed there, it is still itself after the next start.
    rm "$HOME/up"
    windows-app-support open notepad
    is "$(files)" "$kept"

    # The same with no setup there to see it answer.
    windows unseen
    touch "$HOME/up"
    mkdir -p "$HOME/.local/state/windows-app-support/oem"
    cp "$PWD/first/.local/state/windows-app-support/oem/from" "$HOME/.local/state/windows-app-support/oem/"
    windows-app-support open notepad
    is "$(files)" "$kept"

    # One that answered before the setup wrote windows.boot, then killed.
    for how in start "open notepad"; do
      windows "before-$how" "1 hour"
      windows-app-support $how
      is "$(files)" "$kept"
    done

    # One that never answered is dockur's to install again, whatever entries
    # an earlier Windows left; asking for its state changes nothing.
    windows half "1 hour ago"
    windows-app-support status
    windows-app-support-keep if-answered
    # Nor when Stop ends a setup that a launcher waits for.
    touch "$HOME/stopped"
    ! windows-app-support open notepad
    is "$(files)" "custom.iso data.img setup.img win11x64.iso windows.base windows.rom"

    # A container that published Windows' screen is made again without, from
    # the answers it had, once it is stopped and its Windows would boot.
    published() {
      windows "$1"
      compose=$HOME/.local/state/windows-app-support/compose.yml
      mkdir -p "$(dirname "$compose")"
      echo '{"services":{"windows":{"image":"i","environment":{"LANGUAGE":"Slovak"},"ports":["127.0.0.1::8006","127.0.0.1:7181:7180"],"volumes":["'"$storage"':/storage"]}}}' > "$compose"
      echo "$2 {\"7180/tcp\":[{}],\"8006/tcp\":[{}]}" > "$HOME/container"
    }
    published installed exited
    touch "$storage/windows.boot"
    windows-app-support start
    is "$(cat "$HOME/made")" "--in-pod=false --file $compose up --no-start"
    is "$(jq -c '.services.windows | [.environment.LANGUAGE, .ports]' "$compose")" '["Slovak",["127.0.0.1:7181:7180"]]'
    for state in running exited; do
      published "left-$state" "$state"
      [ "$state" = exited ] || touch "$storage/windows.boot"
      losos-container-close windows-app-support Windows
      [ -e "$HOME/container" ]
      [ ! -e "$HOME/made" ]
    done
    touch $out
  ''
