# The edge the PC's traffic leaves through (docs/network-machine.md,
# "Through an edge"), the host's half. The network machine does the work
# (losos-netd's edge thread): it picks the edge the way a LosOS box does,
# enrols itself at the exit with the person's account, and sends the host's
# and its machines' traffic through a WireGuard tunnel there, or nowhere
# while the tunnel is down. In schizo mode Tor carries everything instead,
# and the edge is where it leaves Tor: the machine hands this host the
# edge's onion address and SOCKS account, and the host gives them to the
# Tor gateway (schizo.nix, docs/schizo-mode.md, "Through an edge").
#
# The host keeps only the account, root's alone, and the machine's word on
# how things stand:
#
#   losos-edge                 the status, as JSON
#   losos-edge set <id> [url]  the account, its token on stdin; the URL is
#                              the edge to use when no gateway is in reach
#   losos-edge off             back to the network's own way out
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  schizoAddresses = import ./schizo-addresses.nix;
  inherit (schizoAddresses) edge;
  # The account, and the copy the network machine reads from the host's
  # share (network-machine.nix), which only that machine's QEMU may read.
  stateDir = "/var/lib/losos-edge";
  account = "${stateDir}/account";
  share = "/run/losos-net";
  chainFile = "${edge.hostDir}/${edge.file}";

  # Root's half of `losos-edge set|off`, run by losos-admin-call (admin-call.nix).
  store = pkgs.writeShellApplication {
    name = "losos-edge-store";
    runtimeInputs = [ pkgs.coreutils ];
    text = ''
      umask 077
      mkdir -p ${stateDir}
      case "$1" in
        set)
          id=$2 url=''${3:-}
          IFS= read -r token || [ -n "$token" ]
          case "$id$token$url" in
            *[[:space:]]*) echo "the id, token and URL take no spaces" >&2; exit 2 ;;
          esac
          [ -n "$id" ] && [ -n "$token" ] || { echo "an id and a token" >&2; exit 2; }
          {
            echo "id $id"
            echo "token $token"
            [ -z "$url" ] || echo "url $url"
          } > ${account}.new
          mv ${account}.new ${account}
          ;;
        off) rm -f ${account} ${chainFile} ;;
      esac
      ${lib.getExe shareAccount}
    '';
  };

  # The machine's copy, made again from the account at every boot.
  shareAccount = pkgs.writeShellApplication {
    name = "losos-edge-share";
    runtimeInputs = [ pkgs.coreutils ];
    text = ''
      if [ -e ${account} ]; then
        install -m 0600 -o losos-vm-sys-net ${account} ${share}/edge.new
        mv ${share}/edge.new ${share}/edge
      else
        rm -f ${share}/edge
      fi
    '';
  };

  command = pkgs.writeShellApplication {
    name = "losos-edge";
    runtimeInputs = [
      pkgs.losos-vm-call
      pkgs.losos-admin-call
    ];
    text = ''
      case ''${1:-status} in
        status) exec losos-vm-call call edge-status ;;
        set)
          [ $# = 2 ] || [ $# = 3 ] || { echo "usage: losos-edge set <id> [<url>] (token on stdin)" >&2; exit 2; }
          [ ! -t 0 ] || echo "Paste the token, then press Enter and Ctrl+D." >&2
          exec losos-admin-call call losos-edge "$@"
          ;;
        off) exec losos-admin-call call losos-edge off </dev/null ;;
        *)
          echo "usage: losos-edge [status|set <id> [<url>]|off]" >&2
          exit 2
          ;;
      esac
    '';
  };
in
{
  imports = [
    ./admin-call.nix
    ./edge-exit-chain.nix
  ];

  config = lib.mkIf config.losos.machines.network.enable {
    environment.systemPackages = [ command ];

    losos.adminCalls.losos-edge = {
      command = lib.getExe store;
      purpose = "change the edge this computer's connections leave through";
    };

    systemd.tmpfiles.rules = [ "d ${stateDir} 0700 root root -" ];

    systemd.services.losos-edge-share = {
      description = "Hand the network machine the edge account";
      wantedBy = [ "multi-user.target" ];
      before = [ "losos-service-machine-sys-net.service" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = lib.getExe shareAccount;
      };
    };

    # Settings and `losos-edge` ask how things stand.
    losos.vmCalls.edge-status = {
      inherit (addresses) cid;
      port = addresses.ports.edgeStatus;
      allow = [
        "group:wheel"
        "active-session"
      ];
    };
  };
}
