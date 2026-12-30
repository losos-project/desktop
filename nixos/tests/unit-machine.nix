# A machine of the OS's own, whose unit runs QEMU (service-machine-unit.nix),
# with the portal machine for one: QEMU is a user of the machine's own, with
# its folders from virtiofsd, which is the person; no other machine gets its
# address; and once QEMU has ended, however it did, nothing says that the
# machine runs. What the portal machine does once it is up is
# portal-machine.nix's to test: here it only has to be started.
{
  name = "losos-desktop-unit-machine";

  node.pkgsReadOnly = false;

  nodes.host = {
    imports = [
      ./emulated-guests.nix
      ../modules/libvirt.nix
      ../modules/service-machines.nix
      ../modules/busybox-guests.nix
      ../modules/portal-backend.nix
      ../modules/portal-machine.nix
    ];
    nixpkgs.overlays = [
      (
        final: prev:
        removeAttrs (import ../pkgs final prev) [
          "gtk3"
          "gtk4"
          "qt5"
          "qt6"
        ]
      )
      # derisk takes long to build, and nothing here gets as far as a dialog.
      (final: _: {
        derisk = final.runCommand "derisk" { } "mkdir -p $out/share/dbus-1/services $out/lib/systemd/user";
      })
    ];

    users.users.alice = {
      isNormalUser = true;
      uid = 1000;
    };

    virtualisation = {
      cores = 4;
      memorySize = 3072;
      diskSize = 4096;
    };
  };

  testScript = builtins.readFile ./unit-machine.py + ''

    unit = "losos-service-machine-sys-portal.service"
    shares = "losos-portal-home@alice losos-portal-media@alice"
    virsh = "virsh -c qemu:///system"

    # One of libvirt's machines, by default at the portal machine's address.
    def by_libvirt(name, cid=4104, disk=""):
        return f"""
    <domain type='qemu'>
      <name>{name}</name>
      <memory unit='MiB'>64</memory>
      <os><type arch='x86_64' machine='q35'>hvm</type></os>
      <devices>{disk}<vsock model='virtio'><cid auto='no' address='{cid}'/></vsock></devices>
    </domain>
    """

    def starts():
        sockets = " ".join(f"{share}.socket" for share in shares.split())
        try:
            host.succeed(f"systemctl start {sockets} {unit}")
            # Both have been asked for by then, and QEMU is past its options.
            for share in shares.split():
                host.wait_until_succeeds(f"systemctl is-active {share}.service", timeout=120)
            host.succeed(f"systemctl is-active {unit}")
        except Exception:
            print(host.execute(f"journalctl -b --no-pager -n 60 -u {unit} -u 'losos-portal-*'")[1])
            raise

    host.start()
    host.wait_for_unit("libvirtd.service")
    host.succeed("systemctl start libvirt-defaults.service")

    with subtest("a definition an older LosOS gave libvirt is gone"):
        host.succeed(f"cat > /tmp/old.xml <<'EOF'\n{by_libvirt('sys-portal')}\nEOF")
        host.succeed(
            f"{virsh} define /tmp/old.xml",
            "systemctl restart losos-service-machines-left-libvirt.service",
        )

    # What the relay does before it starts the machine.
    host.succeed(
        "mkdir -p /run/losos-portal/person",
        "echo 'alice:1000:100::/home/alice' > /run/losos-portal/person/person",
        "install -d -m 0750 -g users /run/media/alice",
    )

    with subtest("QEMU is the machine's own user's, and virtiofsd the person's"):
        starts()
        runs_by_itself(host, "sys-portal", 4104)
        for share in shares.split():
            pid = host.succeed(f"systemctl show -P MainPID {share}.service").strip()
            host.succeed(f"test \"$(stat -c %U /proc/{pid})\" = alice")
            host.succeed(f"grep -qx 'CapBnd:\\s*0*' /proc/{pid}/status")
        # Nobody but QEMU's user reaches the person's files through it.
        host.fail(
            "runuser -u qemu-libvirtd -- test -w /run/losos-service-machines/sys-portal/home.sock"
        )

    with subtest("no other machine gets its address"):
        host.succeed(f"cat > /tmp/impostor.xml <<'EOF'\n{by_libvirt('impostor')}\nEOF")
        host.succeed(f"({virsh} create /tmp/impostor.xml 2>&1 || true) | grep -i 'guest cid'")
        host.succeed(f"systemctl is-active {unit}")

    with subtest("neither it nor another machine's QEMU reaches the other's"):
        image = "/var/lib/libvirt/images/neighbour.qcow2"
        disk = f"<disk type='file'><driver name='qemu' type='qcow2'/><source file='{image}'/><target dev='vda'/></disk>"
        host.succeed(
            # As losos-machine makes a person's machine its disk.
            f"{virsh} vol-create-as default neighbour.qcow2 1M --format qcow2",
            f"cat > /tmp/neighbour.xml <<'EOF'\n{by_libvirt('neighbour', 4105, disk)}\nEOF",
            f"{virsh} create /tmp/neighbour.xml",
        )
        monitor = host.succeed("ls /var/lib/libvirt/qemu/domain-*-neighbour/monitor.sock").strip()
        theirs = host.succeed("pgrep -f '[g]uest=neighbour'").split()[0]
        ours = host.succeed(f"systemctl show -P MainPID {unit}").strip()
        for user, kind, path in (
            ("losos-vm-sys-portal", "r", image),
            ("losos-vm-sys-portal", "w", monitor),
            ("losos-vm-sys-portal", "r", f"/proc/{theirs}/mem"),
            ("qemu-libvirtd", "r", f"/proc/{ours}/mem"),
        ):
            host.succeed(f"test -e {path}")
            host.fail(f"runuser -u {user} -- test -{kind} {path}")
        host.succeed(f"{virsh} destroy neighbour")

    with subtest("a QEMU that is killed takes everything with it"):
        host.succeed(f"systemctl kill -s KILL {unit}")
        host.wait_until_fails(f"systemctl is-active {unit}")
        has_ended(host, "sys-portal")
        for share in shares.split():
            host.wait_until_fails(f"systemctl is-active {share}.service")

    with subtest("it starts again, and stops when told"):
        starts()
        host.succeed(f"systemctl stop {unit}")
        has_ended(host, "sys-portal")
        for share in shares.split():
            host.wait_until_fails(f"systemctl is-active {share}.socket")
  '';
}
