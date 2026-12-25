"""Mac apps used from inside LosOS, as a person would."""

import re
import time

from losos_vm.client import client
from losos_vm.machine import PATH
from losos_vm.screen import OVERVIEW, SEARCH


def window(run, app, settle=60):
    """Waits for an app's window to be captured on the Mac and drawn in
    the VM."""
    ok = run.wait_server(rf"capturing {re.escape(app)} ", 300)
    time.sleep(settle)
    return ok


def scenes(machine, run):
    ok = True

    # The nightly can ask for root's password to manage virtual machines
    # soon after sign-in (Apple silicon run 15), and that dialog would take
    # the search's keys: Escape cancels it, and does nothing otherwise.
    for _ in range(2):
        machine.key("esc")
        time.sleep(10)

    # An app started from LosOS's own search, as a person would.
    machine.click(*SEARCH)
    time.sleep(30)
    machine.type("chess", every=1.5)
    time.sleep(30)
    run.picture("03-search-chess")
    machine.key("ret")
    found = window(run, "com.apple.Chess")
    run.picture("04-chess")
    ok &= run.step("Chess started from LosOS's search, as a LosOS window", found)

    # Typing into a macOS app from LosOS.
    client(machine, "open", "com.apple.TextEdit", unit="aw-textedit")
    found = window(run, "com.apple.TextEdit")
    run.picture("05-textedit")
    machine.type("Hello from LosOS!", every=0.8)
    time.sleep(40)
    run.picture("06-textedit-typed")
    ok &= run.step("typed into TextEdit from LosOS", found)

    client(machine, "open", "com.apple.calculator", unit="aw-calculator")
    found = window(run, "com.apple.calculator")
    machine.key("esc")
    machine.type("12*34=", every=1.0)
    time.sleep(40)
    run.picture("07-calculator")
    ok &= run.step("Calculator worked from LosOS (12*34=)", found)

    # A Mac package downloaded inside the VM, opened in macOS.
    status, out = machine.sh(
        f"{PATH}; tag=$(curl -fsSLI -o /dev/null -w '%{{url_effective}}' "
        "https://github.com/rxhanson/Rectangle/releases/latest) && v=${tag##*/v} && "
        "curl -fsSL -o /run/aw/Rectangle$v.dmg https://github.com/rxhanson/Rectangle/releases/download/v$v/Rectangle$v.dmg"
        " && chmod a+r /run/aw/Rectangle*.dmg && ls /run/aw/Rectangle*.dmg",
        timeout=600,
    )
    run.step("downloaded a Mac package inside the VM", status == 0, out[-200:])
    dmg = out.strip().splitlines()[-1] if status == 0 else ""
    client(machine, "send", dmg, unit="aw-send")
    found = run.wait_server(r"saved .*Rectangle.*opened it", 300) and window(run, "com.apple.finder")
    run.picture("08-dmg-opened")
    ok &= run.step("the dmg the VM downloaded opened in macOS, its window in LosOS", found)

    machine.click(*OVERVIEW)
    time.sleep(40)
    run.picture("09-overview")
    machine.key("esc")
    return ok
