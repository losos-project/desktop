"""The VM: its keyboard, pointer and screen over QMP, its serial log, and
a root shell on its second serial port."""

import json
import os
import re
import socket
import time

from losos_vm import log
from losos_vm.screen import PLAIN, SHIFTED

# What a command on the root shell needs first.
PATH = "export PATH=/run/current-system/sw/bin"


class Machine:
    def __init__(self, folder):
        self.folder = folder
        self.shell = None
        self.shell_buffer = b""
        self.commands = 0

    def path(self, name):
        return os.path.join(self.folder, name)

    def qmp(self, *commands):
        s = socket.socket(socket.AF_UNIX)
        s.connect(self.path("qmp.sock"))
        f = s.makefile("rw")
        f.readline()
        f.write(json.dumps({"execute": "qmp_capabilities"}) + "\n")
        f.flush()
        f.readline()
        replies = []
        for command in commands:
            f.write(json.dumps(command) + "\n")
            f.flush()
            while True:
                reply = json.loads(f.readline())
                if "event" not in reply:
                    break
            if "error" in reply:
                log(f"QMP {command['execute']}: {reply['error']}")
            replies.append(reply)
        s.close()
        return replies

    def shot(self, file):
        self.qmp({"execute": "screendump", "arguments": {"filename": file, "format": "png"}})

    def combo(self, keys):
        # Pressed and released in one batch, so a slow compositor can
        # neither repeat a key nor lose one.
        def event(key, down):
            return {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": key}}}

        self.qmp({
            "execute": "input-send-event",
            "arguments": {
                "events": [event(k, True) for k in keys] + [event(k, False) for k in reversed(keys)]
            },
        })

    def type(self, text, every=0.6):
        for c in text:
            if c.isupper():
                keys = ["shift", c.lower()]
            elif c in SHIFTED:
                keys = ["shift", SHIFTED[c]]
            elif c in PLAIN:
                keys = [PLAIN[c]]
            else:
                keys = [c]
            self.combo(keys)
            time.sleep(every)

    def key(self, *names, every=0.6):
        for name in names:
            self.combo(name.split("+"))
            time.sleep(every)

    def click(self, x, y):
        self.qmp({
            "execute": "input-send-event",
            "arguments": {"events": [
                {"type": "abs", "data": {"axis": "x", "value": int(x * 32767)}},
                {"type": "abs", "data": {"axis": "y", "value": int(y * 32767)}},
            ]},
        })
        time.sleep(0.3)
        for down in (True, False):
            self.qmp({
                "execute": "input-send-event",
                "arguments": {"events": [{"type": "btn", "data": {"down": down, "button": "left"}}]},
            })
            time.sleep(0.3)

    def serial(self):
        with open(self.path("serial.log"), "rb") as f:
            return f.read().decode(errors="replace")

    def wait_serial(self, pattern, timeout, since=0):
        end = time.time() + timeout
        while time.time() < end:
            if re.search(pattern, self.serial()[since:]):
                return True
            time.sleep(0.2)
        return False

    def sh(self, command, timeout=60):
        """Runs a command on the root shell, and returns its exit status and
        what it printed."""
        if self.shell is None:
            self.shell = socket.socket(socket.AF_UNIX)
            self.shell.connect(self.path("shell.sock"))
            self.shell.settimeout(1)
        self.commands += 1
        mark = f"__done_{self.commands}__"
        # The echoed command has the marker before `$?`, never a number.
        self.shell.sendall(f"{command}; echo {mark} $?\n".encode())
        end = time.time() + timeout
        while time.time() < end:
            try:
                data = self.shell.recv(65536)
            except socket.timeout:
                data = b""
            self.shell_buffer += data
            text = self.shell_buffer.decode(errors="replace")
            found = re.search(re.escape(mark) + r" (\d+)", text)
            if found:
                self.shell_buffer = b""
                output = re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", text[: found.start()])
                return int(found.group(1)), output
        return None, self.shell_buffer.decode(errors="replace")
