# The PC is a hypervisor: Linux with KVM runs the machines, and libvirt is
# the one place they are defined, started and stopped (docs/hypervisor.md).
# derisk's desktop shows each machine's windows framed in its label colour,
# its Machines app makes and runs them, `losos-machine` installs them, and virt-manager and virsh see the same machines,
# because all of them talk to the same daemon at qemu:///system. Nothing
# here starts QEMU on its own or keeps its own list of machines.
#
# All of it is state under /var/lib/libvirt and /run/libvirt on the root
# partition, so the verity /usr and the update model are untouched, and nothing
# in it is per machine: a PC without hardware virtualisation gets the same
# image, and libvirt reports that its QEMU emulates rather than runs on KVM.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  libvirt = config.virtualisation.libvirtd.package;
  addresses = import ./network-addresses.nix;
in
{
  # libvirt is nixpkgs' own build, untouched, so it substitutes from
  # cache.nixos.org instead of compiling in CI. Only the daemon is here:
  # derisk speaks to it in its own protocol over the socket (derisk-libvirt)
  # and links no libvirt library, so nothing else puts a second libvirt in
  # the image, or any in a service machine.
  virtualisation.libvirtd = {
    enable = true;
    # QEMU for the host's own architecture. The default, pkgs.qemu, emulates
    # every target QEMU has, which is most of its size and nothing a desktop's
    # machines run.
    qemu.package = pkgs.qemu_kvm;
    # QEMU as qemu-libvirtd, with no capabilities. NixOS runs it as root, so
    # a machine that breaks out of QEMU would be root on the host. libvirtd
    # itself stays root: it opens the vsock, network and TPM devices and
    # hands disks and passed-through devices to that account. Files QEMU
    # opens by itself, which are the folders shared over 9p, must be
    # readable by it (nixos/tests/qemu-user.nix).
    qemu.runAsRoot = false;
    # The TPM a Windows machine is given (from `losos-machine`), which
    # Windows 11 will not install without: libvirt runs an swtpm for each
    # such machine and keeps its state beside the machine's.
    qemu.swtpm.enable = true;
    # Machines still running when the PC goes off are asked to shut down.
    # NixOS has libvirt-guests write their memory to /var/lib/libvirt
    # instead, on a root that only a PIN encrypts: a browser's sessions and
    # the keys of open disks. All at once, and two minutes for those that do
    # not listen, such as one still at its installer. They are started
    # again with the PC, as before.
    onShutdown = "shutdown";
    parallelShutdown = 32;
    shutdownTimeout = 120;
  };

  # libvirtd starts at boot, as NixOS has it, rather than only on its socket
  # as this module once made it: it is the control plane now, not a tool
  # someone occasionally opens, and the machines and the network marked to
  # start with the host need it running to start. It still exits two minutes
  # after its last client and machine are gone (the module's --timeout 120),
  # which on a desktop never happens while a session watches the machines.
  #
  # This is libvirt's monolithic daemon, not its modular virtqemud and friends:
  # the NixOS module wires only libvirtd (its config, the qemu.conf it copies to
  # /var/lib/libvirt, the stable emulator links), and taking the modular daemons
  # would mean re-doing that by hand for the same API on the same socket path.

  # Every program that connects without naming a URI (virsh, pm and its libvirt
  # plugin, virt-manager's first connection) reaches the system daemon, where
  # the machines are, rather than a per-user qemu:///session that would have
  # none of them. A session daemon could not give a machine the vsock its
  # windows come through anyway: /dev/vhost-vsock is root's.
  environment.sessionVariables.LIBVIRT_DEFAULT_URI = "qemu:///system";

  # virtio-vsock's host side: the device libvirt gives each machine's
  # <vsock>, and the transport the guests' windows come in over
  # (machine-windows.nix). It loads on demand when QEMU opens
  # /dev/vhost-vsock, but the port is there from boot, before any machine.
  boot.kernelModules = [ "vhost_vsock" ];

  # Whoever opens that device picks a machine's address, and the address is
  # how derisk and the Agent's tools channel know which machine is calling.
  # systemd leaves it open to every account. libvirtd opens it as root and
  # hands it to QEMU, so nobody else needs it. static_node is for the node
  # that is there before the module has loaded.
  services.udev.extraRules = ''
    KERNEL=="vhost-vsock", GROUP="root", MODE="0600", OPTIONS+="static_node=vhost-vsock"
  '';

  # The other end of the guests' windows: derisk starts `waypipe client` for
  # each running machine, by name from the session's PATH, and it turns what
  # the guest's `waypipe server` sends back into Wayland.
  #
  # virt-viewer shows a machine's own screen, which a machine that installs
  # from a CD has for its installer and a Windows machine for its whole
  # desktop; derisk starts it attached through libvirt, on the machine's
  # labelled socket. Windows' apps as windows of their own are Windows app
  # support's, which runs a Windows of its own (windows-apps.nix).
  environment.systemPackages = [
    pkgs.waypipe
    pkgs.virt-viewer
  ];

  # Who may manage machines on qemu:///system. NixOS grants it to the libvirtd
  # group, but people here are systemd-homed records the module system never
  # sees (accounts.nix), so nobody is in that group. Administrators get it
  # instead, the way Ubuntu and Fedora put their installer's admin user in
  # libvirt's group: managing system machines can hand a guest any host disk,
  # so it is an administrator's power, and it is not asked for again on every
  # connection because the desktop, virt-manager and pm connect many times a
  # session. Everyone else is asked for an administrator's password by
  # polkit's agent. Watching (a read-only connection: which machines exist
  # and run, their labels, which vsock address is whose) needs no grant, so
  # every session frames its machines' windows either way.
  security.polkit.extraConfig = ''
    polkit.addRule(function (action, subject) {
      if (action.id === "org.libvirt.unix.manage" && subject.isInGroup("wheel")) {
        return polkit.Result.YES;
      }
      return polkit.Result.NOT_HANDLED;
    });
  '';

  # The default network's addresses. libvirt's own are 192.168.122.0/24, the
  # same on every computer with libvirt, so LosOS running as a machine of
  # virt-manager's or GNOME Boxes' has its router and DNS server at
  # 192.168.122.1, and virbr0 would take that address from them. libvirt
  # looks for such a clash before it starts a network, but only in the main
  # routing table, and the cards' routes are in another
  # (network-machine-links.nix).
  #
  # In the file libvirt keeps the network in, before it starts and reads it,
  # so a computer installed with the old addresses moves at its next boot,
  # with no machine on the network yet. A range someone chose in
  # virt-manager is left alone.
  systemd.services.libvirtd-config.script = lib.mkAfter ''
    sed -i 's/192\.168\.122\./${addresses.machines}./g' /var/lib/libvirt/qemu/networks/default.xml
  '';

  # The `default` storage pool and the `default` network are where `losos-machine`
  # puts every machine's disk and network card, as virt-manager
  # does when told nothing else. NixOS copies libvirt's own definition of the
  # network into /var/lib/libvirt but leaves it stopped, and defines no pool
  # at all; virt-manager offers to make both the first time it is opened. Here
  # they exist and start with the host before anyone asks, through libvirt's
  # own API, so a definition someone changed in virt-manager stays theirs.
  systemd.services.libvirt-defaults = {
    description = "Define and start libvirt's default storage pool and network";
    wantedBy = [ "multi-user.target" ];
    requires = [ "libvirtd.service" ];
    after = [ "libvirtd.service" ];
    # Before machines that were running at shutdown come back, so their
    # disks and network are there.
    before = [ "libvirt-guests.service" ];
    path = [ libvirt ];
    environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    # libvirtd starts what is marked to autostart itself as it comes up, and
    # may still be doing so when this runs. A start that loses that race
    # fails with "already active", so a failed start counts as long as the
    # pool or network is up afterwards; otherwise this unit failed, and
    # losos-boxes-dns after it, and no machine had a network to start on.
    script = ''
      pool_running() { [ "$(virsh -q pool-info default | sed -n 's/^State: *//p')" = running ]; }
      net_active() { [ "$(virsh -q net-info default | sed -n 's/^Active: *//p')" = yes ]; }

      if ! virsh -q pool-info default >/dev/null 2>&1; then
        virsh -q pool-define-as default dir --target /var/lib/libvirt/images
        virsh -q pool-build default
      fi
      virsh -q pool-autostart default
      pool_running || virsh -q pool-start default || pool_running

      virsh -q net-autostart default
      net_active || virsh -q net-start default || net_active
    '';
  };

  # libvirt's network hands its machines addresses and names with dnsmasq on
  # virbr0, and NixOS's firewall drops whatever it was not told to accept,
  # which libvirt's own nftables table cannot overrule: a packet another
  # table drops stays dropped. So the guests could not get an address. DHCP
  # and DNS on that bridge only; forwarding their traffic out is libvirt's
  # own masquerading, which the firewall leaves alone (it filters input).
  networking.firewall.interfaces.virbr0 = {
    allowedUDPPorts = [
      53
      67
    ];
    allowedTCPPorts = [ 53 ];
  };
}
