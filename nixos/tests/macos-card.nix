# Settings > Graphics card, as Android and macOS follow it: what
# losos-draws-with-card reads in derisk's settings, and a stopped macOS made
# again with the card or without it, and with the speed of a clock that is not
# marked as steady (macos-app-support-card.nix). The rest
# of its answers, and its storage, stay as they were. Podman is a stand-in.
{ pkgs }:

let
  stub = name: text: pkgs.writeShellScriptBin name text;
  podman = stub "podman" ''
    case "$1 $2" in
      "inspect --format") cat "$HOME/container" 2> /dev/null ;;
      "container rm") rm "$HOME/container" ;;
    esac
  '';
  losos-draws-with-card = pkgs.callPackage ../pkgs/draws-with-card.nix { dri = "/build/dri"; };
  card = pkgs.callPackage ../pkgs/macos-app-support-card.nix {
    inherit losos-draws-with-card;
    reims = true;
    cpuinfo = "/build/cpuinfo";
    podman-compose = stub "podman-compose" "echo \"$*\" > \"$HOME/made\"";
  };
  # The image LosOS has now draws nothing with a card.
  shipped = card.override { reims = false; };
in
pkgs.runCommand "losos-macos-card"
  {
    nativeBuildInputs = [
      podman
      pkgs.jq
      losos-draws-with-card
      card
    ];
  }
  ''
    export HOME=$PWD
    settings=$HOME/.config/derisk/settings.conf
    compose=$HOME/.local/state/macos-app-support/compose.yml
    mkdir -p "$(dirname "$settings")" "$(dirname "$compose")"
    is() {
      [ "$1" = "$2" ] || { echo "$1, not $2" >&2; exit 1; }
    }

    # A PC without a card, and one with it. A file stands in for its node.
    [ "$PWD" = /build ]
    ! losos-draws-with-card org.derisk.macos
    mkdir dri
    touch dri/renderD128

    # Every app draws with it, until it is on the list, by its whole name.
    losos-draws-with-card org.derisk.macos
    is "$(${pkgs.lib.getExe shipped} wanted)" N
    is "$(macos-app-support-card wanted)" Y
    echo "power.dim_after_min = 5" > "$settings"
    losos-draws-with-card org.derisk.macos
    echo "graphics.off = steam,org.derisk.macos.more" >> "$settings"
    losos-draws-with-card org.derisk.macos
    sed -i 's/steam/org.derisk.macos,steam/' "$settings"
    ! losos-draws-with-card org.derisk.macos
    losos-draws-with-card org.derisk.android

    # The clock's speed is told only in a virtual machine without the mark.
    cpu() {
      printf 'flags\t\t: %s\ncpu MHz\t\t: %s\n' "$1" 1996.249 "$1" 1996.249 > cpuinfo
    }
    cpu "fpu constant_tsc nonstop_tsc svm"
    is "$(macos-app-support-card clock)" ""
    cpu "fpu tsc nonstop_tsc hypervisor"
    is "$(macos-app-support-card clock)" ""
    cpu "fpu tsc hypervisor"
    is "$(macos-app-support-card clock)" tsc-frequency=1996249000
    cpu "fpu constant_tsc nonstop_tsc svm"

    macos() {
      rm -f made
      echo "$1" > container
      macos-app-support-card
    }
    has() {
      jq -c '.services.macos | [.environment.GPU, .environment.RAM_SIZE, .devices, .volumes]' "$compose"
    }
    with='["Y","8G",["/dev/kvm","/dev/dri"],["s:/storage"]]'
    without='["N","8G",["/dev/kvm"],["s:/storage"]]'
    echo '{"services":{"macos":{"image":"i","environment":{"RAM_SIZE":"8G","GPU":"Y"},"devices":["/dev/kvm","/dev/dri"],"volumes":["s:/storage"]}}}' > "$compose"

    is "$(macos-app-support-card wanted)" N
    macos running
    is "$(has)" "$with"
    macos exited
    is "$(has)" "$without"
    is "$(cat made)" "--in-pod=false --file $compose up --no-start"
    # It is made again once.
    macos created
    [ ! -e made ]

    # Switched on again.
    rm "$settings"
    is "$(macos-app-support-card wanted)" Y
    macos exited
    is "$(has)" "$with"
    [ -e made ]

    # A macOS from before gets the clock's speed the next time it starts.
    cpu "fpu tsc hypervisor"
    macos exited
    is "$(has)" "$with"
    is "$(jq -r .services.macos.environment.CPU_FLAGS "$compose")" tsc-frequency=1996249000
    macos created
    [ ! -e made ]
    touch $out
  ''
