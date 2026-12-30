# QEMU's command line for a machine of the OS's own (service-machine-unit.nix).
# Its system call filter, QEMU's own beside systemd's, denies it new processes
# and privileges.
{
  config,
  lib,
  card,
}:
machine:
let
  folder = tag: source: [
    "-fsdev"
    "local,id=${tag},path=${source.path},${
      if source.writable then "security_model=mapped-xattr" else "security_model=none,readonly=on"
    }"
    "-device"
    "virtio-9p-pci,fsdev=${tag},mount_tag=${tag}"
  ];
in
lib.concatLists [
  [
    "${config.virtualisation.libvirtd.qemu.package}/bin/qemu-system-x86_64"
    "-name"
    machine.name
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
    "${machine.boot.kernel}"
    "-initrd"
    "${machine.boot.initrd}"
    "-append"
    machine.boot.cmdline
    # Its console, in the unit's journal.
    "-chardev"
    "stdio,id=console,signal=off"
    "-serial"
    "chardev:console"
    # What plugs something in, or asks the machine to shut down (src/losos-vm).
    "-chardev"
    "socket,id=monitor,path=/run/losos-vm/${machine.name}/monitor.sock,server=on,wait=off"
    "-object"
    "monitor-qmp,id=qmp,chardev=monitor"
    "-object"
    "rng-random,id=random,filename=/dev/urandom"
    "-device"
    "virtio-rng-pci,rng=random"
    # Pages the machine frees go back to the host as it frees them, so an idle
    # machine holds little more than it uses.
    "-device"
    "virtio-balloon-pci,free-page-reporting=on"
  ]
  # /dev/vhost-vsock, the first file systemd hands over (OpenFile=).
  (lib.optionals (machine.cid != null) [
    "-device"
    "vhost-vsock-pci,guest-cid=${toString machine.cid},vhostfd=3"
  ])
  (lib.optionals (machine.disk != null) [
    "-drive"
    "if=none,id=state,file=${machine.disk},format=qcow2,discard=unmap"
    "-device"
    "virtio-blk-pci,drive=state"
  ])
  (lib.concatMap (
    { mac, ... }:
    let
      port = card.portOf mac;
    in
    [
      "-netdev"
      "tap,id=net-${port},ifname=${port},script=no,downscript=no"
      "-device"
      "virtio-net-pci,id=${port},netdev=net-${port},mac=${mac},romfile="
    ]
  ) machine.interfaces)
  # Empty ports for the cards it is given while it runs (src/losos-vm's plug.rs).
  (lib.optionals (machine.interfaces != [ ]) (
    lib.concatMap (n: [
      "-device"
      "pcie-root-port,id=free${toString n},chassis=${toString (100 + n)}"
    ]) (lib.range 0 3)
  ))
  (lib.optionals machine.xhci [
    "-device"
    "qemu-xhci,id=usb,p2=15,p3=15"
  ])
  # PCI devices of the host's, found when it starts (passthrough.nix).
  (lib.optionals machine.passthrough [
    "-readconfig"
    "/run/losos-service-machines/${machine.name}/devices.cfg"
  ])
  (lib.concatLists (lib.mapAttrsToList folder machine.folders))
  (lib.concatLists (
    lib.mapAttrsToList (tag: socket: [
      "-chardev"
      "socket,id=${tag},path=${socket}"
      "-device"
      "vhost-user-fs-pci,chardev=${tag},tag=${tag}"
    ]) machine.virtiofs
  ))
]
