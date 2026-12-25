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
  libvirt = config.virtualisation.libvirtd.package;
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
        libvirt
        pkgs.losos-vm-call
        pkgs.coreutils
      ];
      environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      script = ''
        attach() {
          virsh -q domiflist ${name} | grep -qi "$2" ||
            virsh -q attach-interface ${name} network "$1" --mac "$2" --model virtio --live
        }
        attach ${schizoAddresses.inside.bridge} ${addresses.tor.mac}
        attach ${schizoAddresses.uplink.bridge} ${addresses.torext.mac}
        # Within seconds by itself; at once if the machine answers.
        losos-vm-call call net-apply || true
      '';
      preStop = ''
        losos-vm-call call net-apply || true
        virsh -q detach-interface ${name} network --mac ${addresses.tor.mac} --live || true
        virsh -q detach-interface ${name} network --mac ${addresses.torext.mac} --live || true
      '';
    };
  };
}
