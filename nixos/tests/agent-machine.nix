# The Agent's machine (agent.nix, guest/agent.nix, docs/agent.md, "Its own
# machine"): a person opens the Agent, the host's root end starts their
# machine, `agent-<user>`, hidden from Machines and at the address their
# uid gives it, and the Agent's window reaches the host from that address,
# which is how the desktop frames it as the machine's. Nothing of the
# host's is shared with it: its home is a disk of its own, encrypted with
# a key the person holds, and the key leaves libvirt once the machine has
# it. Its tools channel answers it in the person's session, whatever
# another account listens on. Root and the system's accounts have no
# machine, and the machine stops with its unit.
#
# The desktop's half, derisk's gate and the compositor, is derisk's and is
# tested there; here a listener on the gate's port stands in for it and
# records who connected, as in machines.nix. The machine runs under TCG,
# with the test VM's KVM modules kept out, so it does not depend on nested
# virtualisation the runner may not give.
{ lib, ... }:

{
  name = "losos-desktop-agent-machine";

  node.pkgsReadOnly = false;

  nodes.machine =
    { config, pkgs, ... }:
    {
      imports = [
        ./emulated-guests.nix
        ../modules/libvirt.nix
        ../modules/agent.nix
      ];
      nixpkgs.overlays = [
        (import ../pkgs)
        # The image's derisk (allocator.nix), which the cache has: any other
        # is built here first, 38 minutes on CI.
        (_: prev: { derisk = prev.derisk.override { withHardenedMalloc = true; }; })
      ];

      virtualisation = {
        cores = 4;
        memorySize = 4096;
      };

      # A person, signed in as far as the machine's unit cares: their own
      # systemd runs, which is what it binds itself to.
      users.users.alex = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
      # Someone else on the same computer.
      users.users.sam = {
        isNormalUser = true;
        uid = 1001;
      };

      environment.etc."vsock-listen.py".text = ''
        import socket, sys
        listener = socket.socket(socket.AF_VSOCK, socket.SOCK_STREAM)
        listener.bind((socket.VMADDR_CID_ANY, int(sys.argv[2])))
        listener.listen()
        connection, (cid, port) = listener.accept()
        with open(sys.argv[1], "w") as peer:
            peer.write(str(cid))
      '';

      environment.systemPackages = [
        pkgs.python3
        pkgs.jq
        config.virtualisation.libvirtd.qemu.package
      ];
    };

  testScript = ''
    import re

    virsh = "virsh -c qemu:///system"
    cid = 1_000_000 + 1000
    user = "systemctl --user -M alex@"

    start_all()
    machine.wait_for_unit("libvirtd.service")
    machine.wait_for_unit("user@1000.service")
    machine.wait_for_unit("losos-agent-machine-open.socket")

    with subtest("root has no Agent machine"):
        out = machine.fail("losos-agent-machine open 2>&1")
        assert "uid 0 has no Agent machine" in out, out

    with subtest("another account cannot listen where the machines ask"):
        machine.wait_for_unit("losos-agent-machine-tools.socket")
        machine.succeed("ss -l --vsock | grep -q ':365 '")
        out = machine.fail("runuser -u sam -- python3 /etc/vsock-listen.py /tmp/sam 365 2>&1")
        assert "PermissionError" in out or "Address already in use" in out, out
        # A port numbered after the machine's address is anyone's to take,
        # and nothing asks there.
        machine.succeed(
            f"systemd-run --unit=sam-listens --uid=sam python3 /etc/vsock-listen.py /tmp/sam {cid}"
        )
        machine.wait_until_succeeds(f"ss -l --vsock | grep -q {cid}")

    with subtest("the person's session answers their machine's tools"):
        machine.succeed(
            "mkdir -p /run/user/1000/derisk",
            "echo '{\"accent\":\"#3584e4\"}' > /run/user/1000/derisk/theme.json",
            "chown -R alex /run/user/1000/derisk",
        )
        machine.succeed(f"{user} start losos-agent-tools.service")
        tools = "/run/user/1000/losos-agent-tools.sock"
        machine.wait_until_succeeds(f"test \"$(stat -c %U:%a {tools})\" = alex:600")

    with subtest("opening the Agent starts the person's machine and its window reaches the desktop"):
        machine.succeed("systemd-run --unit=vsock-listen python3 /etc/vsock-listen.py /tmp/peer 7350")
        machine.wait_until_succeeds("ss -l --vsock | grep -q 7350")
        machine.succeed(
            "systemd-run --unit=open-agent --uid=alex -p StandardOutput=file:/tmp/open.log"
            " -p StandardError=file:/tmp/open.log"
            " losos-agent-machine open 'derisk-agent:ask?prompt=hello'"
        )
        machine.wait_for_unit("losos-agent-machine@1000.service")
        xml = machine.succeed(f"{virsh} dumpxml agent-alex")
        assert f"<cid auto='no' address='{cid}'/>" in xml, xml
        metadata = machine.succeed(
            f"{virsh} metadata agent-alex https://losos-project.github.io/xmlns/pm-machine/1"
        )
        assert re.search(r"<\w*:?service>true</", metadata), metadata
        assert re.search(r"<\w*:?person>alex</", metadata), metadata
        machine.wait_until_succeeds("test -s /tmp/peer", timeout=1500)
        peer = machine.succeed("cat /tmp/peer").strip()
        assert peer == str(cid), f"the window came from {peer}, the machine is {cid}"
        machine.wait_until_succeeds("! systemctl is-active open-agent.service", timeout=120)
        print(machine.succeed("cat /tmp/open.log"))
        machine.succeed("systemctl show -p Result open-agent.service | grep -qx Result=success")

    with subtest("the machine read the desktop's theme through the tools channel"):
        machine.succeed(
            "journalctl --no-pager _SYSTEMD_USER_UNIT=losos-agent-tools.service"
            " | grep -q \"read the desktop's theme\""
        )
        machine.succeed("systemctl is-active sam-listens.service")

    with subtest("the machine has nothing of the host's but the store, and its own disk is the person's to open"):
        shares = re.findall(r"<source dir='([^']*)'", xml)
        assert shares == ["/nix/store"], f"the machine is handed {shares}"
        key = "/home/alex/.local/share/losos/agent-machine.key"
        machine.succeed(f"test \"$(stat -c %U:%a {key})\" = alex:600")
        disk = "/var/lib/losos-agent-machine/1000/home.qcow2"
        info = machine.succeed(f"qemu-img info --force-share {disk}")
        assert re.search(r"encrypted:\s*yes", info), info
        # Its home was made there: a new disk is 2 MiB of LUKS header.
        machine.wait_until_succeeds(
            f"test $(qemu-img info --force-share --output=json {disk} | jq '.[\"actual-size\"]') -gt 4000000",
            timeout=600,
        )
        out = machine.succeed(f"{virsh} secret-list")
        assert "1b0e3f5a" not in out, out
        machine.fail("test -e /run/losos-agent-machine/1000/key")

    with subtest("the machine stops with its unit, and starts again on the same disk"):
        machine.succeed("systemctl stop losos-agent-machine@1000.service")
        machine.succeed(f"{virsh} domstate agent-alex | grep -q 'shut off'")
        before = machine.succeed(f"stat -c %i {disk}")
        machine.succeed("systemctl start losos-agent-machine@1000.service")
        machine.succeed(f"{virsh} domstate agent-alex | grep -q running")
        assert machine.succeed(f"stat -c %i {disk}") == before, "the disk was made again"

    with subtest("the machine starts again after a power cut, its unit never stopped"):
        machine.succeed("sync")
        machine.crash()
        machine.start()
        machine.wait_for_unit("libvirtd.service")
        machine.wait_for_unit("user@1000.service")
        machine.succeed(f"{virsh} domstate agent-alex | grep -q 'shut off'")
        machine.succeed("systemctl start losos-agent-machine@1000.service")
        machine.succeed(f"{virsh} domstate agent-alex | grep -q running")

    with subtest("the computer's shutdown stops the machine, and never saves its memory to disk"):
        machine.shutdown()
        machine.start()
        machine.wait_for_unit("libvirtd.service")
        journal = machine.succeed("journalctl -b -1 --no-pager -u libvirt-guests.service")
        assert "Stopped libvirt guests" in journal, journal
        assert "agent-alex" not in journal, journal
        machine.succeed("test -z \"$(ls -A /var/lib/libvirt/qemu/save)\"")

    with subtest("memory saved all the same is deleted, not started from"):
        machine.wait_for_unit("user@1000.service")
        machine.succeed("systemctl start losos-agent-machine@1000.service")
        machine.succeed(f"{virsh} managedsave agent-alex")
        machine.succeed("test -e /var/lib/libvirt/qemu/save/agent-alex.save")
        machine.wait_until_succeeds("systemctl show -P ActiveState losos-agent-machine@1000.service | grep -qx inactive")
        machine.succeed("systemctl start losos-agent-machine@1000.service")
        machine.succeed(f"{virsh} domstate agent-alex | grep -q running")
        machine.fail("test -e /var/lib/libvirt/qemu/save/agent-alex.save")
        machine.succeed("systemctl stop losos-agent-machine@1000.service")

    with subtest("a key without an end does not fill /run"):
        machine.succeed(f"runuser -u alex -- ln -sf /dev/zero {key}")
        machine.fail("systemctl start losos-agent-machine@1000.service")
        log = machine.succeed("journalctl --no-pager -u losos-agent-machine@1000.service")
        assert "No space left on device" not in log, log
        machine.fail("test -e /run/losos-agent-machine/1000/key")
  '';
}
