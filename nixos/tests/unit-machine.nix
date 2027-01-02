# A machine of the OS's own, whose unit runs QEMU (service-machine-unit.nix),
# with the portal machine for one: QEMU is a user of the machine's own, with
# its folders from virtiofsd, which is the person; no other machine gets its
# address; and once QEMU has ended, however it did, nothing says that the
# machine runs. The portal machine starts with the PC, has nobody's folders
# before someone signs in, and is rid of them once they sign out. What it does
# once it is up is portal-machine.nix's to test: here it only has to be started.
{ lib, ... }:

{
  name = "losos-desktop-unit-machine";

  node.pkgsReadOnly = false;

  nodes.host = {
    imports = [
      ./emulated-guests.nix
      ../modules/hypervisor.nix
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
      password = "alice";
    };

    # The host has no KVM (emulated-guests.nix).
    systemd.services.losos-portal-early.unitConfig.ConditionPathExists = lib.mkForce [ ];

    virtualisation = {
      cores = 4;
      memorySize = 3072;
      diskSize = 4096;
    };
  };

  testScript = builtins.readFile ./unit-machine.py + ''

    unit = "losos-service-machine-sys-portal.service"
    shares = "losos-portal-home@alice losos-portal-media@alice"
    person = "/run/losos-portal/person/person"
    keeper = "busctl --timeout=120 call org.losos.Machines /org/losos/Machines org.losos.Machines"

    # A machine that is not the OS's own, by default at the portal machine's
    # address.
    def another(name, cid=4104, disk=""):
        return f"""
    <domain type='kvm'>
      <name>{name}</name>
      <memory unit='MiB'>64</memory>
      <os><type arch='x86_64' machine='q35'>hvm</type></os>
      <devices>{disk}<vsock model='virtio'><cid auto='no' address='{cid}'/></vsock></devices>
    </domain>
    """

    def says():
        print(host.execute(f"journalctl -b --no-pager -n 60 -u {unit} -u 'losos-portal-*'")[1])

    # Alice is at the screen, and QEMU has asked for both of her folders.
    def signs_in():
        host.wait_until_tty_matches("1", "login: ")
        host.send_chars("alice\n")
        host.wait_until_tty_matches("1", "Password: ")
        host.send_chars("alice\n")
        try:
            for share in shares.split():
                host.wait_until_succeeds(f"systemctl is-active {share}.service", timeout=120)
            host.succeed(f"systemctl is-active {unit}", f"grep -q ^alice:1000: {person}")
        except Exception:
            says()
            raise

    # Hers are let go of, and the machine runs again, for nobody.
    def signs_out():
        host.succeed("loginctl terminate-user alice")
        try:
            host.wait_until_succeeds(
                f"test ! -e {person} && systemctl is-active {unit}", timeout=180
            )
        except Exception:
            says()
            raise
        for share in shares.split():
            host.fail(f"systemctl is-active {share}.service {share}.socket")

    host.start()
    host.wait_for_unit("losos-machines-resume.service")

    with subtest("what an older LosOS had of it in libvirt does not come along"):
        host.succeed(
            "mkdir -p /var/lib/libvirt/qemu",
            f"cat > /var/lib/libvirt/qemu/sys-portal.xml <<'EOF'\n{another('sys-portal')}\nEOF",
            "systemctl restart losos-machines-carry.service",
            "test ! -e /var/lib/losos-machine-definitions/sys-portal",
        )

    with subtest("it starts with the PC, with nobody's folders"):
        host.wait_until_succeeds(f"systemctl is-active {unit}", timeout=120)
        host.fail(f"test -e {person}")
        host.fail("systemctl is-active 'losos-portal-home@*' 'losos-portal-media@*'")

    with subtest("QEMU is the machine's own user's, and virtiofsd the person's"):
        signs_in()
        runs_by_itself(host, "sys-portal", 4104)
        for share in shares.split():
            pid = host.succeed(f"systemctl show -P MainPID {share}.service").strip()
            host.succeed(f"test \"$(stat -c %U /proc/{pid})\" = alice")
            host.succeed(f"grep -qx 'CapBnd:\\s*0*' /proc/{pid}/status")
        # Nobody but QEMU's user reaches the person's files through it.
        host.fail(
            "runuser -u nobody -- test -w /run/losos-service-machines/sys-portal/home.sock"
        )

    with subtest("no other machine gets its address"):
        host.succeed(f"cat > /tmp/impostor.xml <<'EOF'\n{another('impostor')}\nEOF")
        host.succeed(f"{keeper} Define s \"$(cat /tmp/impostor.xml)\"")
        host.fail(f"{keeper} Start s impostor")
        host.succeed(f"systemctl is-active {unit}", "test ! -e /run/losos-machines/impostor.xml")

    with subtest("neither it nor another machine's QEMU reaches the other's"):
        image = "/var/lib/libvirt/images/neighbour.qcow2"
        disk = "<disk type='volume'><driver name='qemu' type='qcow2'/><source pool='default' volume='neighbour.qcow2'/><target dev='vda' bus='virtio'/></disk>"
        host.succeed(
            f"cat > /tmp/neighbour.xml <<'EOF'\n{another('neighbour', 4105, disk)}\nEOF",
            # As losos-machine makes a person's machine its disk.
            f"{keeper}.Disks Create stss neighbour.qcow2 1048576 \"\" \"\"",
            f"{keeper} Define s \"$(cat /tmp/neighbour.xml)\"",
            f"{keeper} Start s neighbour",
        )
        theirs = host.succeed("systemctl show -P MainPID losos-machine@neighbour.service").strip()
        ours = host.succeed(f"systemctl show -P MainPID {unit}").strip()
        them = host.succeed(f"stat -c %u /proc/{theirs}").strip()
        us = host.succeed("id -u losos-vm-sys-portal").strip()
        for user, kind, path in (
            (us, "r", image),
            (us, "w", "/run/losos-vm/neighbour/monitor.sock"),
            (us, "r", f"/proc/{theirs}/mem"),
            (them, "w", "/run/losos-vm/sys-portal/monitor.sock"),
            (them, "r", f"/proc/{ours}/mem"),
        ):
            host.succeed(f"test -e {path}")
            host.fail(f"setpriv --reuid {user} --regid 65534 --clear-groups test -{kind} {path}")
        host.succeed(f"{keeper} PowerOff s neighbour")

    with subtest("a QEMU that is killed takes everything with it"):
        host.succeed(f"systemctl kill -s KILL {unit}")
        host.wait_until_fails(f"systemctl is-active {unit}")
        has_ended(host, "sys-portal")
        for share in shares.split():
            host.wait_until_fails(f"systemctl is-active {share}.service")

    with subtest("it starts afresh once its person has signed out, and stops when told"):
        signs_out()
        signs_in()
        signs_out()
        host.succeed(f"systemctl stop {unit}")
        has_ended(host, "sys-portal")
  '';
}
