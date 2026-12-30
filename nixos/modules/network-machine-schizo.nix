# Schizo mode (schizo.nix) with the network machine (network-machine.nix):
# the machine joins the gateway's two networks, as Whonix's first
# Workstation on the inside and the gateway's router on its uplink.
# schizo-hold.nix tells it the mode, which it keeps when this unit stops.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  schizoAddresses = import ./schizo-addresses.nix;
  inherit (addresses) name;
  card = import ./service-machine-card.nix { inherit lib pkgs; };
  schizoFlag = "/var/lib/losos/schizo";
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    systemd.services.losos-net-schizo = {
      description = "Route the network machine through the Tor gateway";
      partOf = [
        "losos-schizo.target"
        "losos-service-machine-${name}.service"
      ];
      wantedBy = [ "losos-schizo.target" ];
      requires = [
        "losos-schizo-hold.service"
        "losos-schizo-network.service"
        "losos-service-machine-${name}.service"
      ];
      after = [
        "losos-schizo-hold.service"
        "losos-schizo-network.service"
        "losos-service-machine-${name}.service"
        "losos-vm-call-relay.service"
      ];
      unitConfig.ConditionPathExists = schizoFlag;
      path = [
        pkgs.losos-vm-call
        pkgs.coreutils
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      script = ''
        ${card.plug name schizoAddresses.inside.bridge addresses.tor.mac}
        ${card.plug name schizoAddresses.uplink.bridge addresses.torext.mac}
        # Within seconds by itself; at once if the machine answers.
        losos-vm-call call net-apply || true
      '';
      preStop = ''
        losos-vm-call call net-apply || true
        ${card.unplug name addresses.tor.mac}
        ${card.unplug name addresses.torext.mac}
      '';
    };
  };
}
