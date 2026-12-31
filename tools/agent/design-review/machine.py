"""A virtual machine's input and screen, over QEMU's own protocol (QMP)."""

import json
import os
import socket
import time

PLAIN = {
    " ": "spc", "-": "minus", "=": "equal", "[": "bracket_left", "]": "bracket_right",
    "\\": "backslash", ";": "semicolon", "'": "apostrophe", ",": "comma", ".": "dot",
    "/": "slash", "`": "grave_accent", "\n": "ret", "\t": "tab",
}
SHIFTED = dict(zip('~!@#$%^&*()_+{}|:"<>?', "`1234567890-=[]\\;',./"))
# What people call keys, where QEMU has another name.
NAMES = {
    "super": "meta_l", "win": "meta_l", "meta": "meta_l", "enter": "ret", "return": "ret",
    "escape": "esc", "space": "spc", "del": "delete", "pageup": "pgup", "pagedown": "pgdn",
    "control": "ctrl", "print": "print",
}
BUTTONS = ("left", "middle", "right", "wheel-up", "wheel-down", "wheel-left", "wheel-right")

# A PC without KVM is slow, and needs more.
SETTLE = int(os.environ.get("SETTLE_SECONDS", "4"))


class Machine:
    def __init__(self, qmp):
        connection = socket.socket(socket.AF_UNIX)
        connection.connect(qmp)
        self.stream = connection.makefile("rw", encoding="utf-8")
        self.stream.readline()
        self.call("qmp_capabilities")
        self.size = (1, 1)
        self.shown = None  # the last picture

    def call(self, name, **arguments):
        self.stream.write(json.dumps({"execute": name, "arguments": arguments}) + "\n")
        self.stream.flush()
        while True:
            answer = json.loads(self.stream.readline())
            if "error" in answer:
                raise ValueError(answer["error"]["desc"])
            if "return" in answer:
                return answer["return"]

    def send(self, *events):
        self.call("input-send-event", events=[{"type": kind, "data": data} for kind, data in events])

    def point(self, x, y):
        """Move the mouse, to thousandths of the screen's width and height."""
        if not (0 <= x <= 1000 and 0 <= y <= 1000):
            raise ValueError(f"{x} {y} is not on the screen, which goes from 0 0 to 1000 1000")
        self.send(
            ("abs", {"axis": "x", "value": x * 32767 // 1000}),
            ("abs", {"axis": "y", "value": y * 32767 // 1000}),
        )
        time.sleep(0.15)

    def press(self, button):
        if button not in BUTTONS:
            raise ValueError(f"no such button: {button}")
        for down in (True, False):
            self.send(("btn", {"down": down, "button": button}))
            time.sleep(0.05)

    def drag(self, x, y, to_x, to_y):
        self.point(x, y)
        self.send(("btn", {"down": True, "button": "left"}))
        try:
            for step in range(1, 11):
                self.point(x + (to_x - x) * step // 10, y + (to_y - y) * step // 10)
        finally:
            self.send(("btn", {"down": False, "button": "left"}))

    def key(self, keys):
        codes = [NAMES.get(key) or PLAIN.get(key) or key for key in keys]
        self.call("send-key", keys=[{"type": "qcode", "data": code} for code in codes])
        time.sleep(0.15)

    def write(self, text):
        for letter in text:
            if letter in SHIFTED or letter.isupper():
                self.key(["shift", SHIFTED.get(letter, letter.lower())])
            else:
                self.key([letter])

    def settle(self, path):
        """Take a picture once the screen has changed and then stands still.

        A PC that was just resumed can need a while before it answers a click,
        and something may move on its screen meanwhile. So half of
        SETTLE_SECONDS always goes by, and all of it if nothing changes.
        """
        before, still = None, 0
        time.sleep(SETTLE / 2)
        for _ in range(SETTLE):
            time.sleep(0.5)
            self.call("screendump", filename=str(path), format="png")
            now = path.read_bytes()
            still = still + 1 if now == before else 0
            before = now
            if still >= 2 and now != self.shown:
                break
        self.shown = now
        self.size = tuple(int.from_bytes(now[at : at + 4], "big") for at in (16, 20))
