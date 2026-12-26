# A sys-net that boots nothing, for tests of what the host does around it.
{ lib, pkgs, ... }:

{
  # sys-net as libvirt sees it: a machine with nothing to boot, for its
  # cards to be plugged into.
  systemd.services.losos-service-machine-sys-net = {
    script = lib.mkForce ''
      # What the real one would find in its share as it starts.
      cp /run/losos-net/vpn /run/sys-net-found 2>/dev/null || true
      virsh -q domstate sys-net 2>/dev/null | grep -qx running ||
        virsh -q create ${pkgs.writeText "sys-net.xml" ''
          <domain type='qemu'>
            <name>sys-net</name>
            <memory unit='MiB'>32</memory>
            <os><type arch='x86_64' machine='pc'>hvm</type></os>
            <!-- Without it QEMU plugs nothing into a running machine. -->
            <features><acpi/></features>
          </domain>
        ''}
    '';
    preStop = lib.mkForce "virsh -q destroy sys-net || true";
    path = [ pkgs.gnugrep ];
  };
  systemd.services.losos-service-machine-sys-net-watch.enable = false;
}
