# What the host asks of the network machine over losos-vm-call
# (network-machine.nix): `nmcli`, and to apply schizo mode.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  inherit (addresses) name;
  nm = config.networking.networkmanager.package;
  devices = "/run/losos-service-machines/${name}/devices";

  # The host's `nmcli`: the network machine's while it holds the cards,
  # the host's own while the host does, so it always reaches the
  # NetworkManager that has them.
  nmcliShim = pkgs.writeShellApplication {
    name = "nmcli";
    runtimeInputs = [
      pkgs.losos-vm-call
      pkgs.coreutils
    ];
    text = ''
      if [ -n "$(ls ${devices}/pci-*.xml 2>/dev/null)" ]; then
        exec losos-vm-call call nmcli "$@"
      fi
      exec ${nm}/bin/nmcli "$@"
    '';
  };
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    environment.systemPackages = [ (lib.hiPrio nmcliShim) ];

    losos.vmCalls = {
      # Whoever NetworkManager let change the network on the host: its own
      # group, administrators, and the person at the screen.
      nmcli = {
        inherit (addresses) cid;
        port = addresses.ports.nmcli;
        allow = [
          "group:networkmanager"
          "group:wheel"
          "active-session"
        ];
      };
      # Root's alone: losos-net-schizo (network-machine-schizo.nix).
      net-apply = {
        inherit (addresses) cid;
        port = addresses.ports.apply;
      };
    };
  };
}
