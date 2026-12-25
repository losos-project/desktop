# `nix run .#vm`: the image in QEMU with UEFI firmware, for flake.nix's apps.
{ pkgs, qcow2 }:

pkgs.writeShellApplication {
  name = "losos-desktop-vm";
  runtimeInputs = [
    pkgs.qemu
    pkgs.coreutils
  ];
  # A writable copy, grown to a size first boot can lay a whole disk
  # out on: repart needs room for slot B, root, /home and swap, and
  # refuses a disk under about 51G with two 16G /usr slots.
  text = ''
    disk=''${LOSOS_DISK:-losos-desktop.qcow2}
    vars=''${disk%.qcow2}-efivars.fd
    if [ ! -e "$disk" ]; then
      qemu-img create -f qcow2 -F qcow2 -b ${qcow2} "$disk" 64G
    fi
    # The firmware's variable store is per machine and writable.
    # Limine records which loader started and which partition
    # the boot came from (LoaderInfo, LoaderDevicePartUUID).
    if [ ! -e "$vars" ]; then
      install -m 0644 ${pkgs.OVMF.variables} "$vars"
    fi
    exec qemu-system-x86_64 -machine q35,accel=kvm:tcg \
      -drive if=pflash,format=raw,readonly=on,file=${pkgs.OVMF.firmware} \
      -drive if=pflash,format=raw,file="$vars" \
      -m 4096 -smp 4 \
      -device virtio-vga -device virtio-net-pci,netdev=n0 -netdev user,id=n0 \
      -drive if=virtio,file="$disk" "$@"
  '';
}
