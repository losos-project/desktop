# The edge that schizo mode leaves Tor through (edge-exit.nix): the network
# machine's word on it, handed to the Tor gateway in the file it reads.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  inherit (import ./schizo-addresses.nix) edge;
  account = "/var/lib/losos-edge/account";
  schizoFlag = "/var/lib/losos/schizo";
  chainFile = "${edge.hostDir}/${edge.file}";

  # The Tor gateway's file follows the machine's word while schizo mode is
  # on and an edge is set. Until the machine has enrolled, and whenever it
  # cannot say, the file is a placeholder or the last good one: the
  # gateway's chain takes the file's presence as "leave through the edge",
  # refuses what it cannot carry there, and so never falls back to Tor's
  # own exits. Only an edge turned off, or schizo mode, takes the file
  # away. 9p shows the gateway no change as it happens, and it looks for
  # the file every two seconds; so does this. Its group is QEMU's, from the
  # folder (schizo.nix), which is how the gateway may read it.
  pending = pkgs.writeShellApplication {
    name = "losos-edge-chain-pending";
    runtimeInputs = [ pkgs.coreutils ];
    text = ''
      if [ -e ${account} ] && [ -e ${schizoFlag} ]; then
        if [ ! -e ${chainFile} ]; then
          umask 027
          mkdir -p ${edge.hostDir}
          # Not a file losos-edge-chain can use, so it refuses everything.
          echo '{"pending":true}' > ${chainFile}
        fi
      else
        rm -f ${chainFile}
      fi
    '';
  };

  chain = pkgs.writeShellApplication {
    name = "losos-edge-chain-host";
    runtimeInputs = [
      pkgs.losos-vm-call
      pkgs.coreutils
      pkgs.diffutils
    ];
    text = ''
      while :; do
        ${lib.getExe pending}
        if [ -e ${chainFile} ] && json=$(losos-vm-call call edge-chain 2>/dev/null) &&
          [ -n "$json" ] && ! printf '%s\n' "$json" | cmp -s - ${chainFile}; then
          umask 027
          printf '%s\n' "$json" > ${chainFile}.new
          mv ${chainFile}.new ${chainFile}
        fi
        sleep 2
      done
    '';
  };
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    systemd.services.losos-edge-chain = {
      description = "Hand the Tor gateway the edge to leave Tor through";
      bindsTo = [ "losos-service-machine-sys-net.service" ];
      after = [
        "losos-service-machine-sys-net.service"
        "losos-vm-call-relay.service"
      ];
      wantedBy = [ "losos-service-machine-sys-net.service" ];
      serviceConfig = {
        ExecStart = lib.getExe chain;
        Restart = "always";
        RestartSec = 2;
      };
    };

    # The placeholder is there before the gateway's first look, which runs
    # before Tor starts.
    systemd.services.losos-edge-chain-pending = {
      description = "Hold the Tor gateway to the edge until it is enrolled";
      wantedBy = [ "losos-service-machine-losos-tor-gateway.service" ];
      before = [ "losos-service-machine-losos-tor-gateway.service" ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = lib.getExe pending;
      };
    };

    # Root's alone: it holds the edge's SOCKS password.
    losos.vmCalls.edge-chain = {
      inherit (addresses) cid;
      port = addresses.ports.edgeChain;
    };
  };
}
