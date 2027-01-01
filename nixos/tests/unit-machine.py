# What a machine that its unit runs must be like (service-machine-unit.nix),
# for portal-machine.nix, qemu-user.nix and unit-machine.nix.


def runs_by_itself(host, name, cid=None):
    """QEMU is the machine's own user's, confined, and known by its address."""
    unit = f"losos-service-machine-{name}.service"
    folder = f"/run/losos-vm/{name}"
    # QEMU listens a moment after its unit has started.
    host.wait_until_succeeds(f"test -S {folder}/monitor.sock", timeout=60)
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
    # A crash writes nothing of the machine to disk.
    host.succeed(f"test \"$(systemctl show -P LimitCORE {unit})\" = 0")
    # Only root can give it orders.
    host.succeed(f"test \"$(stat -c '%U %a' {folder})\" = 'losos-vm-{name} 700'")
    # Only root says who it is, and it says so to everyone.
    record = f"/run/losos-machines/{name}.xml"
    host.succeed(f"test \"$(stat -c '%U %a' {record})\" = 'root 644'")
    if cid is not None:
        host.succeed(f"grep -q \"address='{cid}'\" {record}")
    host.fail(f"runuser -u losos-vm-{name} -- touch /run/losos-machines/impostor.xml")
    # Its user gets no vsock address of its own.
    host.fail(f"runuser -u losos-vm-{name} -- sh -c ': < /dev/vhost-vsock'")


def folders_are_readable(host, name):
    """QEMU opens the folders it shares over 9p, and all in them, by itself."""
    pid = host.succeed(f"systemctl show -P MainPID losos-service-machine-{name}.service").strip()
    args = host.succeed(f"tr '\\0' '\\n' < /proc/{pid}/cmdline").splitlines()
    for share in (arg for arg in args if arg.startswith("local,")):
        source = share.split("path=")[1].split(",")[0]
        if source == "/nix/store":
            continue
        shut = host.succeed(f"runuser -u losos-vm-{name} -- find {source} ! -readable 2>&1").strip()
        assert not shut, f"{name}'s QEMU cannot read {shut}"


def has_ended(host, name):
    """Nothing says any more that the machine is at an address."""
    # losos-vm gives it half a minute to shut down, and ends it after that.
    host.wait_until_fails(f"test -e /run/losos-machines/{name}.xml", timeout=90)
    host.fail(f"pgrep -u losos-vm-{name}")
