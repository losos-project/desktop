# A sys-net that boots nothing, for tests of what the host does around it: its
# unit (service-machine-unit.nix) with a QEMU that has a monitor, and ports for
# cards to be plugged into. PCI Express's own hotplug lets a card go without a
# guest to agree.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  systemd.services.losos-service-machine-sys-net.serviceConfig = {
    # What the real one would find in its share as it starts.
    ExecStartPre = [
      "+${pkgs.writeShellScript "sys-net-finds" ''
        cp /run/losos-net/vpn /run/sys-net-found 2>/dev/null || true
      ''}"
    ];
    ExecStart = lib.mkForce (toString [
      "${config.virtualisation.libvirtd.qemu.package}/bin/qemu-system-x86_64"
      "-name sys-net -machine q35 -accel tcg -m 32 -nodefaults -display none"
      "-global ICH9-LPC.acpi-pci-hotplug-with-bridge-support=off"
      "-monitor none -qmp unix:/run/losos-vm/sys-net/monitor.sock,server=on,wait=off"
      (map (n: "-device pcie-root-port,id=free${toString n},chassis=${toString (100 + n)}") (
        lib.range 0 3
      ))
    ]);
    # It has no one in it to ask.
    ExecStop = lib.mkForce [ ];
  };
}
