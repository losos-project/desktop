# Which account QEMU runs as (libvirt.nix), for the tests whose hosts run
# machines: qemu-user.nix, machines.nix and portal-machine.nix.


def qemu_is_unprivileged(host):
    """Every QEMU on `host` is libvirt's own user's, with no capabilities."""
    pids = host.succeed("pgrep -f '[q]emu-system-x86_64.*-name guest='").split()
    for pid in pids:
        status = dict(
            line.split(":", 1) for line in host.succeed(f"cat /proc/{pid}/status").splitlines()
        )
        name = host.succeed(f"tr '\\0' ' ' < /proc/{pid}/cmdline | grep -o 'guest=[^,]*'").strip()
        assert set(status["Uid"].split()) == {"301"}, f"{name} runs as {status['Uid']}"
        for caps in ("CapPrm", "CapEff", "CapAmb"):
            assert int(status[caps], 16) == 0, f"{name} has {caps} {status[caps]}"
        assert status["Seccomp"].strip() == "2", f"{name} has no system call filter"
    return len(pids)


def shares_are_readable(host, machine):
    """QEMU opens the folders it shares over 9p, and all in them, by itself."""
    xml = host.succeed(f"virsh -c qemu:///system dumpxml {machine}")
    for share in xml.split("<filesystem ")[1:]:
        share = share.split("</filesystem>")[0]
        source = share.split("<source dir='")[1].split("'")[0]
        if source == "/nix/store" or "type='virtiofs'" in share:
            continue
        shut = host.succeed(f"runuser -u qemu-libvirtd -- find {source} ! -readable 2>&1").strip()
        assert not shut, f"{machine}'s QEMU cannot read {shut}"
