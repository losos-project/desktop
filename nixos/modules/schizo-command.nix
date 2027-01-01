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

  # Limine's menu starts the kernel as the mode asks (schizo-kernel.nix). The
  # tests that take schizo.nix alone have no Limine.
  limine = config.system.build.limine or null;

  command = pkgs.writeShellApplication {
    name = "losos-schizo";
    runtimeInputs = [
      pkgs.coreutils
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
          gateway="shut off"
          systemctl -q is-active losos-service-machine-${name}.service && gateway=running
          echo "gateway=$gateway"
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
          echo "kernel=$kernel"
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
      ]
      ++ lib.optional (limine != null) limine.limineMenu;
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
      ''
      # The mode is on or off by now, whatever becomes of the menu.
      + lib.optionalString (limine != null) ''
        losos-limine-menu --esp "$(bootctl --print-esp-path)" \
          || echo "The boot menu could not be written: the next start keeps the kernel settings it had." >&2
      '';
    };
  };
}
