# Windows' container as its apps need it to draw with the PC's card
# (docs/windows-graphics.md): a stopped one is made again once, with the
# port's folder and the QEMU that shares Windows' memory
# (windows-app-support-card.nix), and what that QEMU is started with
# (windows-card/qemu.nix). Podman and QEMU are stand-ins.
{ pkgs }:

let
  stub = name: text: pkgs.writeShellScriptBin name text;
  podman = stub "podman" ''
    case "$1 $2" in
      "inspect --format") cat "$HOME/container" 2> /dev/null ;;
      "container rm") rm "$HOME/container" ;;
    esac
  '';
  qemu = pkgs.callPackage ../pkgs/windows-card/qemu.nix { };
  card = pkgs.callPackage ../pkgs/windows-app-support-card.nix {
    windows-card-qemu = qemu;
    systemd = stub "systemctl" "echo \"$*\" >> \"$HOME/units\"";
    podman-compose = stub "podman-compose" "echo \"$*\" > \"$HOME/made\"";
  };
in
pkgs.runCommand "losos-windows-card-container"
  {
    nativeBuildInputs = [
      podman
      pkgs.jq
      card
    ];
  }
  ''
    export HOME=$PWD
    state=$HOME/.local/state/windows-app-support
    compose=$state/compose.yml
    storage=$HOME/storage
    mkdir "$storage"
    is() {
      [ "$1" = "$2" ] || { echo "$1, not $2" >&2; exit 1; }
    }

    # Nobody has a Windows, and nothing is made for one.
    windows-app-support-card
    [ ! -e "$state" ]

    windows() {
      rm -f made
      echo "$1" > container
      windows-app-support-card
    }
    mkdir -p "$state"
    echo '{"services":{"windows":{"image":"i","environment":{"PASSWORD":"p"},"volumes":["'"$storage"':/storage"]}}}' > "$compose"
    without='exited [{"Destination":"/storage"}]'
    with='exited [{"Destination":"/storage"},{"Destination":"/card"}]'

    # One that runs is left until it stops, and so is one whose disk the next
    # start would delete.
    windows "running [{\"Destination\":\"/storage\"}]"
    [ ! -e made ]
    windows "$without"
    [ ! -e made ]
    touch "$storage/windows.boot"
    windows "$without"
    is "$(cat made)" "--in-pod=false --file $compose up --no-start"
    is "$(jq -c '.services.windows | [.environment.PASSWORD, .volumes]' "$compose")" \
      "[\"p\",[\"$storage:/storage\",\"$state/card:/card\",\"$state/qemu:/usr/local/bin/qemu-system-x86_64:ro\"]]"
    # Once.
    windows "$with"
    [ ! -e made ]
    is "$(jq '.services.windows.volumes | length' "$compose")" 3
    grep -Fx -- "--user start --no-block losos-windows-card.service" units

    # QEMU as dockur starts it: the memory is as large as dockur says.
    is "$(stat -c %a "$state/qemu")" 755
    printf '#!${pkgs.runtimeShell}\necho "$*"\n' > qemu
    chmod +x qemu
    mkdir card
    touch card/port
    sed -e "s#/usr/bin/qemu-system-x86_64#$HOME/qemu#" -e "s#/card/port#$HOME&#" \
      -e "1s#.*#\#!${pkgs.runtimeShell}#" "$state/qemu" > wrapped
    chmod +x wrapped
    is "$(./wrapped --version)" --version
    [ -e card/port ]
    ./wrapped -name windows -m 7936M -smp 4 > started
    [ ! -e card/port ]
    grep -F -- "-name windows -m 7936M -smp 4 " started
    grep -F -- "memory-backend-memfd,id=losos-memory,share=on,seal=on,size=7936M" started
    grep -F -- "path=$HOME/card/port,server=on,wait=off" started
    # What it does not know is QEMU's.
    is "$(./wrapped -m max)" "-m max"
    touch $out
  ''
