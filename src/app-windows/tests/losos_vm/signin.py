"""From the login prompt to the person's desktop."""

import time

from losos_vm.boot import PASSWORD, USER
from losos_vm.machine import PATH
from losos_vm.screen import CLOSE, SKIP_TOUR


def sign_in(machine, run):
    if not run.step("booted to a login prompt", machine.wait_serial(r"login:", 3600)):
        return None
    # The VM suspends when nobody touches it, which stops the test.
    machine.sh(
        f"{PATH}; for t in sleep suspend hibernate hybrid-sleep suspend-then-hibernate; do "
        "ln -sf /dev/null /run/systemd/system/$t.target; done; systemctl daemon-reload"
    )
    end = time.time() + 1200
    while time.time() < end:
        status, out = machine.sh(f"{PATH}; systemctl is-active display-manager")
        if status == 0:
            break
        time.sleep(10)
    # The greeter draws a while after its service starts.
    time.sleep(90)
    run.picture("01-greeter")
    uid = machine.sh(f"{PATH}; id -u {USER}")[1].strip().splitlines()[-1]
    end = time.time() + 1200
    type_at = 0
    while time.time() < end:
        status, _ = machine.sh(f"test -S /run/user/{uid}/wayland-1")
        if status == 0:
            break
        # The password field has the focus, under the only user. Keys typed
        # before a slow greeter has drawn it are lost, so they are typed
        # again until the person's session starts.
        if time.time() > type_at and machine.sh(f"test -d /run/user/{uid}")[0] != 0:
            machine.type(PASSWORD + "\n", every=0.8)
            type_at = time.time() + 120
        time.sleep(10)
    else:
        run.picture("02-no-session")
        run.step("signed in", False)
        return None
    # derisk's desktop shows a couple of minutes after the session starts
    # under emulation.
    time.sleep(180)
    # Where QEMU's network looks like a captive portal, a "Sign in to
    # network" window opens first; it is closed, and the welcome tour
    # skipped. Neither click lands on anything when they are not there.
    machine.click(*CLOSE)
    time.sleep(20)
    machine.click(*SKIP_TOUR)
    time.sleep(20)
    run.picture("02-desktop")
    run.step("signed in", True)
    return uid
