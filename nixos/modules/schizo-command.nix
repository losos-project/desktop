# What turns schizo mode (schizo.nix) on and off and says how far it is: the
# losos-schizo command. The unit it starts is schizo-switch.nix's.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./schizo-addresses.nix;
  inherit (addresses) edge;
  inherit (import ./schizo-host.nix { inherit config; })
    flag
    name
    progress
    standalone
    ;

  machine = "losos-service-machine-${name}.service";
  # What sends the host's connections to the gateway.
  routed = [
    "losos-schizo-network.service"
  ]
  ++ lib.optional (!standalone) "losos-net-schizo.service";

  command = pkgs.writeShellApplication {
    name = "losos-schizo";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.curl
      pkgs.systemd
    ];
    text = ''
      mode=off
      [ -e ${flag} ] && mode=on
      # Whether the kernel runs with the settings the mode asks for
      # (schizo-kernel.nix), which it takes only as it starts.
      started=on
      running=" $(cat /proc/cmdline) "
      for param in ${lib.escapeShellArgs config.losos.schizo.kernelParams}; do
        case $running in *" $param "*) ;; *) started=off ;; esac
      done
      case $mode-$started in
        on-on) kernel=active ;;
        off-off) kernel=off ;;
        *) kernel=restart ;;
      esac
      # Set: connections leave Tor through the edge (losos-edge-chain in the
      # gateway), and nowhere while it cannot be reached.
      edge=none
      [ -e ${edge.hostDir}/${edge.file} ] && edge="set"
      # Whether units are all up: on, or starting while one still waits.
      state() {
        said=on
        for unit in "$@"; do
          case $(systemctl show -P ActiveState "$unit") in
            active) continue ;;
            activating) ;;
            *) [ -n "$(systemctl show -P Job "$unit")" ] || { echo off; return; } ;;
          esac
          said=starting
        done
        echo "$said"
      }
      case ''${1-} in
        "")
          echo "$mode"
          ;;
        on | off)
          # polkit refuses systemctl to everyone but root (system-control.nix).
          # The person at the screen may start this unit without a password.
          if [ "$(id -u)" = 0 ]; then
            systemctl start "losos-schizo@$1.service"
          else
            losos-system start "losos-schizo@$1.service"
          fi
          [ "$1" = "$started" ] || echo "Restart to give the kernel the settings for this."
          ;;
        status)
          echo "mode=$mode"
          gateway=$(state ${machine})
          case $gateway in
            on) gateway=running ;;
            off) gateway="shut off" ;;
          esac
          echo "gateway=$gateway"
          tor=off
          if [ "$mode" = on ]; then
            echo "kill-switch=$(state losos-schizo-kill-switch.service)"
            echo "route=$(state ${lib.concatStringsSep " " routed})"
            # Without KVM the gateway is emulated, and takes minutes to start.
            if [ -e /dev/kvm ]; then echo "emulated=no"; else echo "emulated=yes"; fi
            tor=connecting
            # Nothing until the gateway's Tor has answered once.
            said=
            [ "$gateway" != running ] || said=$(cat ${progress} 2>/dev/null) || said=
            case $said in
              *tor-progress=*) echo "booted=yes" ;;
              *) echo "booted=no" ;;
            esac
            while IFS= read -r line; do
              case $line in
                tor=*) tor=''${line#tor=} ;;
                tor-*) printf '%s\n' "$line" ;;
              esac
            done <<< "$said"
          fi
          echo "tor=$tor"
          echo "edge=$edge"
          echo "kernel=$kernel"
          ;;
        check)
          # Where a connection leaves, by the Tor Project's own answer, asked
          # as any program would ask: through Tor, or not at all.
          [ "$mode" = on ] || { echo "schizo mode is off" >&2; exit 1; }
          answer=$(curl --silent --fail --max-time 60 https://check.torproject.org/api/ip) || answer=
          case "$edge $answer" in
            *" ") echo "leaves=nowhere" ;;
            *'"IsTor":true'*) echo "leaves=tor" ;;
            "set "*) echo "leaves=edge" ;;
            *) echo "leaves=unknown" ;;
          esac
          ;;
        *)
          echo "usage: losos-schizo [on|off|status|check]" >&2
          exit 2
          ;;
      esac
    '';
  };
in
{
  config = {
    environment.systemPackages = [ command ];
  };
}
