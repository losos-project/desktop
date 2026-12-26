# QEMU's command line for a service machine that runs without libvirt
# (service-machine-qemu.nix). QEMU's own system call filter, which denies it
# new processes and privileges, is libvirt's, and so is most of the rest.
{
  config,
  lib,
  boot,
}:
name: machine:
let
  os = boot name machine;
in
lib.concatLists [
  [
    "${config.virtualisation.libvirtd.qemu.package}/bin/qemu-system-x86_64"
    "-name"
    name
    "-nodefaults"
    "-no-user-config"
    "-display"
    "none"
    "-sandbox"
    "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny"
    "-machine"
    "q35,memory-backend=memory"
    # KVM when the host has it, QEMU's emulation of a CPU otherwise.
    "-accel"
    "kvm"
    "-accel"
    "tcg"
    "-cpu"
    "max"
    "-smp"
    (toString machine.cpus)
    "-m"
    "${toString machine.memory}M"
    # Shared, as virtiofsd reads and writes the machine's memory.
    "-object"
    "memory-backend-memfd,id=memory,size=${toString machine.memory}M,share=on"
    "-kernel"
    "${os.kernel}"
    "-initrd"
    "${os.initrd}"
    "-append"
    os.cmdline
    # Its console, in the unit's journal.
    "-chardev"
    "stdio,id=console,signal=off"
    "-serial"
    "chardev:console"
    "-object"
    "rng-random,id=random,filename=/dev/urandom"
    "-device"
    "virtio-rng-pci,rng=random"
    "-device"
    "virtio-balloon-pci,free-page-reporting=on"
    # /dev/vhost-vsock, the first file systemd hands over (OpenFile=).
    "-device"
    "vhost-vsock-pci,guest-cid=${toString machine.cid},vhostfd=3"
  ]
  (lib.concatLists (
    lib.mapAttrsToList (tag: folder: [
      "-fsdev"
      "local,id=${tag},path=${folder},security_model=none,readonly=on"
      "-device"
      "virtio-9p-pci,fsdev=${tag},mount_tag=${tag}"
    ]) ({ nix-store = "/nix/store"; } // machine.folders)
  ))
  (lib.concatLists (
    lib.mapAttrsToList (tag: socket: [
      "-chardev"
      "socket,id=${tag},path=${socket}"
      "-device"
      "vhost-user-fs-pci,chardev=${tag},tag=${tag}"
    ]) machine.virtiofs
  ))
]
