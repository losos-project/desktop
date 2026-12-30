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
  inherit (import ./schizo-host.nix { inherit config; }) flag name standalone;
  libvirt = config.virtualisation.libvirtd.package;

  command = pkgs.writeShellApplication {
    name = "losos-schizo";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.systemd
      libvirt
    ];
    text = ''
      mode=off
      [ -e ${flag} ] && mode=on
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
          state=$(virsh -r -c qemu:///system domstate ${name} 2>/dev/null | head -n1 || true)
          echo "gateway=''${state:-none}"
          # Tor's DNSPort answers once Tor has built a circuit, so a name it
          # resolves means Tor is through. Only asked while on: off, it
          # would be asked of the network directly.
          tor=off
          if [ "$mode" = on ]; then
            tor=connecting
            if timeout 10 resolvectl query --cache=no --legend=no torproject.org >/dev/null 2>&1; then
              tor=connected
            fi
          fi
          echo "tor=$tor"
          # Set: connections leave Tor through the edge (losos-edge-chain
          # in the gateway), and nowhere while it cannot be reached.
          edge=none
          [ -e ${edge.hostDir}/${edge.file} ] && edge="set"
          echo "edge=$edge"
          ;;
        *)
          echo "usage: losos-schizo [on|off|status]" >&2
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
            systemctl stop losos-schizo.target ${lib.optionalString standalone "losos-schizo-identity.service"}
            ;;
          *)
            echo "losos-schizo: '$1' is neither on nor off" >&2
            exit 2
            ;;
        esac
      ''
      + lib.optionalString standalone ''
        nmcli general reload conf
        nmcli networking off
        nmcli networking on
      '';
    };
  };
}
