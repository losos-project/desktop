"""One run of the test: what passed, and the pictures and logs it leaves."""

import json
import os
import re
import subprocess
import sys
import time

from losos_vm import log
from losos_vm.machine import PATH


class Run:
    def __init__(self, machine, out, server_log):
        self.machine = machine
        self.out = out
        self.server_log = server_log
        self.steps = []
        self.started = time.time()

    def step(self, name, ok, note=""):
        self.steps.append({
            "step": name,
            "ok": ok,
            "seconds": round(time.time() - self.started),
            "note": note,
        })
        log(f"{'ok' if ok else 'FAILED'}: {name} {note}")
        with open(os.path.join(self.out, "steps.json"), "w") as f:
            json.dump(self.steps, f, indent=2)
        return ok

    def picture(self, name):
        """The VM's screen, and this Mac's beside it where there is one."""
        self.machine.shot(os.path.join(self.out, f"{name}.png"))
        if sys.platform == "darwin":
            subprocess.run(["screencapture", "-x", os.path.join(self.out, f"{name}-mac.png")])

    def wait_server(self, pattern, timeout):
        """Waits for the Mac's server to say something, such as that it
        has started capturing an app's window."""
        end = time.time() + timeout
        while time.time() < end:
            with open(self.server_log, errors="replace") as f:
                if re.search(pattern, f.read()):
                    return True
            time.sleep(1)
        return False

    def client_log(self):
        return self.machine.sh(
            f"{PATH}; journalctl --no-pager -o cat _SYSTEMD_USER_UNIT=aw.service | tail -n 400",
            timeout=60,
        )[1]
