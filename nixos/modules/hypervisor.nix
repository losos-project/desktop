# The PC is a hypervisor: Linux with KVM runs the machines, each as QEMU in a
# systemd unit of its own (docs/hypervisor.md). The OS's own are
# service-machines.nix's; everyone else's are kept by org.losos.Machines
# (machine-keeper.nix), which derisk's Machines app, `losos-machine` and the
# rest ask. There is no libvirt: its polkit action let any program of an
# administrator's give a machine any disk of the host's.
#
# What there is of a machine is state under /var/lib and /run on the root
# partition, so the verity /usr and the update model are untouched, and nothing
# in it is per machine: a PC without hardware virtualisation gets the same
# image, and its machines are emulated.
{ pkgs, ... }:

{
  imports = [
    ./machine-networks.nix
    ./machine-keeper.nix
    ./vsock.nix
  ];

  # What a machine's network card is made of.
  boot.kernelModules = [ "tun" ];

  # The other end of the guests' windows: derisk starts `waypipe client` for
  # each running machine, by name from the session's PATH, and it turns what
  # the guest's `waypipe server` sends back into Wayland.
  #
  # remote-viewer shows a machine's own screen, which a machine that installs
  # from a CD has for its installer and a Windows machine for its whole
  # desktop; derisk starts it on the machine's own socket. Windows' apps as
  # windows of their own are Windows app support's, which runs a Windows of
  # its own (windows-apps.nix).
  environment.systemPackages = [
    pkgs.waypipe
    pkgs.virt-viewer
  ];
}
