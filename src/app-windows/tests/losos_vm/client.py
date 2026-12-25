"""app-windows inside the VM: fetched, started in the session, and asked for
more."""

import functools
import http.server
import os
import re
import threading
import time

from losos_vm.boot import USER
from losos_vm.machine import PATH

# The client inside the VM, from the bundle, pointed at this Mac.
SERVER = "10.0.2.2:7180"
CLIENT = f"/run/aw/run.sh --server {SERVER} --token-file /run/aw/token --software"


def serve(folder):
    """The bundle over HTTP, for the VM to fetch from 10.0.2.2:8000."""
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=folder)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 8000), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def start_client(machine, run, token):
    # LosOS reaches the network and its DNS through a machine of its own,
    # which does not run here. So it uses the card's routes itself, which are
    # in table 100 for that machine, and asks QEMU's DNS server.
    status, out = machine.sh(
        f"{PATH}; card=$(ip -o route show table 100 default | sed 's/.* dev //; s/ .*//') && "
        "ip rule add priority 99 lookup 100 && resolvectl dns $card 10.0.2.3 && "
        "resolvectl domain $card '~.' && resolvectl query github.com"
    )
    run.step("gave the VM the network", status == 0, out[-300:])
    status, out = machine.sh(
        f"{PATH}; mkdir -p /run/aw && curl -sSf http://10.0.2.2:8000/bundle.tar | tar -x -C /run/aw"
        " && chmod -R a+rX /run/aw", timeout=600)
    if not run.step("fetched app-windows into the VM", status == 0, out[-300:]):
        return False
    # Over the VM's serial line, not HTTP, which anyone here could read.
    install = f"{PATH}; echo '{open(token).read().strip()}' | install -m 600 -o {USER} /dev/stdin /run/aw/token"
    if not run.step("gave the VM the server's token", machine.sh(install)[0] == 0):
        return False
    status, out = client(machine, f"--exec '{CLIENT}'", "show", unit="aw")
    if not run.step("started app-windows in the session", status == 0, out[-300:]):
        return False
    end = time.time() + 300
    while time.time() < end:
        if re.search(r"macOS apps listed", run.client_log()):
            break
        time.sleep(10)
    else:
        run.step("macOS apps listed in LosOS", False, run.client_log()[-500:])
        with open(os.path.join(run.out, "why.log"), "w") as f:
            f.write(why(machine, "aw"))
        return False
    time.sleep(30)
    return run.step("macOS apps listed in LosOS", True)


def client(machine, *arguments, unit):
    # The bundle's libxkbcommon looks for keyboard layouts and compose
    # tables where Ubuntu keeps them, and crashes building a compose table
    # when they are not there; the image has them in the store.
    return machine.sh(
        f"{PATH}; xkb=$(ls -d /nix/store/*-xkeyboard-config-*/share/X11/xkb | head -1); "
        "locale=$(ls -d /nix/store/*-libx11-*/share/X11/locale | head -1); "
        f"systemd-run --user -M {USER}@ -u {unit} --setenv=WAYLAND_DISPLAY=wayland-1 "
        "--setenv=XKB_CONFIG_ROOT=$xkb --setenv=XLOCALEDIR=$locale --setenv=RUST_BACKTRACE=1 "
        f"/run/current-system/sw/bin/sh {CLIENT} " + " ".join(arguments)
    )


def why(machine, unit):
    """What became of a client that stopped: its unit, and what the
    kernel and systemd-coredump saw."""
    return machine.sh(
        f"{PATH}; systemctl --user -M {USER}@ status {unit} --no-pager -l | tail -n 15; "
        "journalctl -b -k --no-pager | tail -n 15; coredumpctl --no-pager list | tail -n 5",
        timeout=60,
    )[1]
