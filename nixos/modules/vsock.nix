# virtio-vsock's host side: the transport between the host and its machines,
# their windows among it (machine-windows.nix).
{
  # It loads on demand when QEMU opens /dev/vhost-vsock, but the port is there
  # from boot, before any machine.
  boot.kernelModules = [ "vhost_vsock" ];

  # Whoever opens that device picks a machine's address, and the address is
  # how derisk and the Agent's tools channel know which machine is calling.
  # systemd leaves it open to every account. systemd, for the units that run a
  # machine, and libvirtd open it as root and hand it to QEMU, so nobody else
  # needs it. static_node is for the node that is there before the module has
  # loaded.
  services.udev.extraRules = ''
    KERNEL=="vhost-vsock", GROUP="root", MODE="0600", OPTIONS+="static_node=vhost-vsock"
  '';

  # systemd-tmpfiles opens it to everyone too. Of two lines for one path the
  # later counts, and it reads its files by name, systemd's own at `static-`.
  systemd.tmpfiles.settings.vhost-vsock."/dev/vhost-vsock".z = {
    user = "root";
    group = "root";
    mode = "0600";
  };
}
