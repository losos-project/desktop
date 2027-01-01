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

  # The host's `nmcli`: the network machine's, the host's own, or both's,
  # by who has the cards.
  nmcliShim = pkgs.writeShellApplication {
    name = "nmcli";
    runtimeInputs = [
      pkgs.losos-vm-call
      pkgs.coreutils
      pkgs.gnugrep
    ];
    runtimeEnv = {
      HOST_NMCLI = "${nm}/bin/nmcli";
      MACHINE_CARDS = "/run/losos-service-machines/${name}/devices";
      NETWORK_CARDS = "/sys/class/net";
    };
    text = builtins.readFile ./losos-nmcli.sh;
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
