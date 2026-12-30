# Which account QEMU runs as (machine-unit.nix), for the tests whose hosts run
# machines of a person's: machines.nix.


def qemu_is_unprivileged(host):
    """Every QEMU on `host` is an account of its own, with no capabilities."""
    users = set()
    pids = host.succeed("pgrep -f '[q]emu-system-x86_64.*-name guest='").split()
    for pid in pids:
        status = dict(
            line.split(":", 1) for line in host.succeed(f"cat /proc/{pid}/status").splitlines()
        )
        name = host.succeed(f"tr '\\0' ' ' < /proc/{pid}/cmdline | grep -o 'guest=[^,]*'").strip()
        uids = set(status["Uid"].split())
        # systemd's range for accounts that last as long as their unit.
        assert len(uids) == 1 and 61184 <= int(min(uids)) <= 65519, f"{name} runs as {uids}"
        users |= uids
        for caps in ("CapPrm", "CapEff", "CapAmb"):
            assert int(status[caps], 16) == 0, f"{name} has {caps} {status[caps]}"
        assert status["Seccomp"].strip() == "2", f"{name} has no system call filter"
    assert len(users) == len(pids), users
    return len(pids)
