# The Agent's machine (agent.nix, guest/agent.nix, docs/agent.md, "Its own
# machine"): a person opens the Agent, the host's root end starts their
# machine, `agent-<user>`, hidden from Machines and at the address their
# uid gives it, and the Agent's window reaches the host from that address,
# which is how the desktop frames it as the machine's. Nothing of the
# host's is shared with it: its home is a disk of its own, encrypted with
# a key the person holds, and the key is gone from the host's /run once the
# machine has it. Its tools channel answers it in the person's session, and its windows
# come to that session's desktop, whatever another account listens on. Root
# and the system's accounts have no machine, and the machine stops with its
# unit.
#
# The desktop's half, a waypipe client for each machine and the compositor,
# is derisk's and is tested there; here a listener on the client's socket
# stands in for it and records what came. The machine runs under TCG,
# with the test VM's KVM modules kept out, so it does not depend on nested
# virtualisation the runner may not give.
{ lib, ... }:

{
  name = "losos-desktop-agent-machine";

  node.pkgsReadOnly = false;

  nodes.machine = ./agent-computer.nix;

  testScript = ''
    import re

    record = "/run/losos-machines/agent-alex.xml"
    unit = "losos-machine@agent\\x2dalex.service"
    cid = 1_000_000 + 1000
    user = "systemctl --user -M alex@"

    def off():
        machine.succeed(f"systemctl show -P ActiveState '{unit}' | grep -qx inactive")
        machine.fail(f"test -e {record}")

    start_all()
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
        machine.wait_for_unit("losos-machine-windows.socket")
        out = machine.fail("runuser -u sam -- python3 /etc/vsock-listen.py /tmp/sam 7350 2>&1")
        assert "Address already in use" in out, out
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
        client = "/run/user/1000/derisk/machines/agent-alex.waypipe"
        machine.succeed(
            f"systemd-run --unit=window-listen --uid=alex python3 /etc/window-listen.py {client} /tmp/window"
        )
        machine.wait_for_file(client)
        machine.succeed(
            "systemd-run --unit=open-agent --uid=alex -p StandardOutput=file:/tmp/open.log"
            " -p StandardError=file:/tmp/open.log"
            " losos-agent-machine open 'derisk-agent:ask?prompt=hello'"
        )
        machine.wait_for_unit("losos-agent-machine@1000.service")
        xml = machine.succeed(f"cat {record}")
        assert f"<cid auto='no' address='{cid}'/>" in xml, xml
        assert "<pm:service>true</" in xml and "<pm:person>alex</" in xml, xml
        try:
            machine.wait_until_succeeds("test -s /tmp/window", timeout=1500)
        except Exception:
            print(machine.execute("journalctl -b --no-pager -n 40 -t losos-portal; ss --vsock -a")[1])
            raise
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
        machine.succeed("test -z \"$(ls -A /run/losos-machine-keys)\"")

    with subtest("the machine stops with its unit, and starts again on the same disk"):
        machine.succeed("systemctl stop losos-agent-machine@1000.service")
        off()
        before = machine.succeed(f"stat -c %i {disk}")
        machine.succeed("systemctl start losos-agent-machine@1000.service")
        machine.succeed(f"systemctl is-active '{unit}'")
        assert machine.succeed(f"stat -c %i {disk}") == before, "the disk was made again"

    with subtest("the machine and its unit stay while the machines' keeper starts again"):
        machine.succeed("systemctl stop losos-machine-keeper.service")
        machine.succeed("sleep 12; systemctl is-active losos-agent-machine@1000.service")
        machine.succeed("systemctl stop losos-agent-machine@1000.service")
        off()
        machine.succeed("systemctl start losos-agent-machine@1000.service")

    with subtest("the machine starts again after a power cut, its unit never stopped"):
        machine.succeed("sync")
        machine.crash()
        machine.start()
        machine.wait_for_unit("user@1000.service")
        off()
        machine.succeed("systemctl start losos-agent-machine@1000.service")
        machine.succeed(f"systemctl is-active '{unit}'")

    with subtest("it stops with the computer, and waits for its key to start again"):
        machine.shutdown()
        machine.start()
        machine.wait_for_unit("losos-machines-resume.service")
        machine.wait_for_unit("user@1000.service")
        journal = machine.succeed("journalctl -b -1 --no-pager -o cat -u 'losos-machine@*'")
        assert "Stopped The machine agent-alex" in journal, journal
        off()

    with subtest("a key without an end does not fill /run"):
        machine.succeed(f"runuser -u alex -- ln -sf /dev/zero {key}")
        machine.fail("systemctl start losos-agent-machine@1000.service")
        # Not `log`, which is the test driver's own.
        journal = machine.succeed("journalctl --no-pager -u losos-agent-machine@1000.service")
        assert "No space left on device" not in journal, journal
        machine.succeed("test -z \"$(ls -A /run/losos-machine-keys)\"")
  '';
}
