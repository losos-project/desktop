# What a machine that its unit runs without libvirt must be like
# (service-machine-qemu.nix), for portal-machine.nix and unit-machine.nix.


def runs_by_itself(host, name, cid):
    """QEMU is the machine's own user's, confined, and known by its address."""
    unit = f"losos-service-machine-{name}.service"
    pid = host.succeed(f"systemctl show -P MainPID {unit}").strip()
    status = dict(
        line.split(":", 1) for line in host.succeed(f"cat /proc/{pid}/status").splitlines()
    )
    uid = host.succeed(f"id -u losos-vm-{name}").strip()
    assert uid != "0" and set(status["Uid"].split()) == {uid}, status["Uid"]
    for caps in ("CapPrm", "CapEff", "CapAmb", "CapBnd"):
        assert int(status[caps], 16) == 0, f"{caps} {status[caps]}"
    assert status["NoNewPrivs"].strip() == "1"
    # systemd's filter and QEMU's own.
    assert status["Seccomp"].strip() == "2"
    assert int(status["Seccomp_filters"]) >= 2, status["Seccomp_filters"]
    # libvirt has no part in it, and nobody can give it orders.
    host.fail(f"virsh -c qemu:///system dominfo {name}")
    host.fail(f"tr '\\0' ' ' < /proc/{pid}/cmdline | grep -E -- '-(qmp|monitor|mon) '")
    # Only root says who it is, and it says so to everyone.
    record = f"/run/losos-machines/{name}.xml"
    host.succeed(f"test \"$(stat -c '%U %a' {record})\" = 'root 644'")
    host.succeed(f"grep -q \"address='{cid}'\" {record}")
    host.fail(f"runuser -u losos-vm-{name} -- touch /run/losos-machines/impostor.xml")
    # Its user gets no vsock address of its own.
    host.fail(f"runuser -u losos-vm-{name} -- sh -c ': < /dev/vhost-vsock'")


def has_ended(host, name):
    """Nothing says any more that the machine is at an address."""
    host.wait_until_fails(f"test -e /run/losos-machines/{name}.xml", timeout=30)
    host.fail(f"pgrep -u losos-vm-{name}")
