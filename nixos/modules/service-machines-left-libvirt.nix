# What a version whose service machines were libvirt's left there
# (service-machines.nix): their definitions, which the desktop would list
# beside the running machines, and the networks they were on. The version
# before this one, started again, defines them all anew.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  names = lib.attrNames config.losos.serviceMachines;
  networks = [
    "losos-up"
    "losos-wan"
    "losos-tor"
    "losos-torext"
    "losos-vpn"
    "losos-vpnext"
  ];
  list = "/var/lib/libvirt/libvirt-guests";
in
{
  config = lib.mkIf (names != [ ]) {
    systemd.services.losos-service-machines-left-libvirt = {
      description = "Have libvirt forget the machines it no longer runs";
      wantedBy = [ "multi-user.target" ];
      requires = [ "libvirtd.service" ];
      after = [ "libvirtd.service" ];
      # That starts what ran when the PC was turned off.
      before = [ "libvirt-guests.service" ];
      path = [
        config.virtualisation.libvirtd.package
        pkgs.gnused
      ];
      environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
      serviceConfig.Type = "oneshot";
      script = ''
        for name in ${toString names}; do
          id=$(virsh -q domuuid "$name" 2>/dev/null) || continue
          [ ! -f ${list} ] || sed -i "s/ $id//g" ${list}
          virsh -q undefine "$name" --managed-save || true
        done
        for name in ${toString networks}; do
          virsh -q net-info "$name" >/dev/null 2>&1 || continue
          virsh -q net-destroy "$name" >/dev/null 2>&1 || true
          virsh -q net-undefine "$name" || true
        done
      '';
    };
  };
}
