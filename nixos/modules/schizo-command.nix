# How schizo mode (schizo.nix) is turned on and off, and what says whether it
# is: the losos-schizo command, and the unit it starts.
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
          [ "$(id -u)" = 0 ] || exec losos-system start "losos-schizo@$1.service"
          exec systemctl start "losos-schizo@$1.service"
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

    # What `losos-schizo on|off` and Settings have losos-system start. Each
    # link goes down and up again, for the MAC address the mode gives it.
    systemd.services."losos-schizo@" = {
      description = "Turn schizo mode %i";
      path = [
        pkgs.coreutils
        pkgs.systemd
        config.networking.networkmanager.package
      ];
      serviceConfig.Type = "oneshot";
      scriptArgs = "%i";
      script = ''
        case $1 in
          on)
            mkdir -p "$(dirname ${flag})"
            touch ${flag}
            systemctl start losos-schizo.target
            ;;
          off)
            # And the network machine's file, which nothing else takes away
            # (schizo-hold.nix).
            rm -f ${flag} /run/losos-net/schizo
            # Stopping the target does not wait for its parts, and
            # NetworkManager must not read the random addresses again below.
            systemctl stop losos-schizo.target losos-schizo-identity.service
            ;;
          *)
            echo "losos-schizo: '$1' is neither on nor off" >&2
            exit 2
            ;;
        esac
        nmcli general reload conf
      ''
      + (
        if standalone then
          ''
            nmcli networking off
            nmcli networking on
          ''
        else
          # Only the cards the host had to keep: the network machine is on the
          # host's bridges, which would be made again without it.
          ''
            nmcli -t -f DEVICE,TYPE,STATE device | while IFS=: read -r card type state; do
              case $type:$state in
                ethernet:connected | wifi:connected)
                  nmcli device disconnect "$card"
                  nmcli --wait 0 device connect "$card"
                  ;;
              esac
            done
          ''
      );
    };
  };
}
