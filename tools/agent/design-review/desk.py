"""The screen, mouse and keyboard of a virtual machine, for a coding agent.

    desk.py QMP SOCKET FOLDER

QEMU answers at QMP. The agent asks at SOCKET by HTTP, with one command as the
request's body (tools/agent/design-review/desk), and gets a picture of the screen.
FOLDER keeps every picture, `steps.txt` with what was done before each, and
the agent's `verdict.md`. Nothing that the agent sends names a file or runs a
program here.
"""

import http.server
import os
import pathlib
import socketserver
import subprocess
import sys
import time

from machine import Machine

LONGEST = 60  # seconds of waiting, and notches of the wheel
MOST_TEXT = 2000
MOST_VERDICT = 100_000


class Desk:
    def __init__(self, machine, folder):
        self.machine = machine
        self.folder = folder
        self.shown = 0
        machine.settle(folder / "000.png")  # says how large the screen is

    def do(self, line):
        """Do one command, and return the picture of what came of it.

        The PC stands still between two commands. Its screen doesn't lock while
        a slow model thinks, and the model has the processor to itself.
        """
        self.machine.call("cont")
        time.sleep(2)  # its memory may have to come back from the disk first
        try:
            return self.act(line)
        finally:
            self.machine.call("stop")

    def act(self, line):
        name, _, rest = line.strip().partition(" ")
        words = rest.split()
        crop = None
        if name == "look":
            pass
        elif name == "zoom":
            crop = [int(word) for word in words[:4]]
            if len(crop) != 4 or min(crop) < 0 or min(crop[2:]) < 20 or max(crop[:2]) > 980:
                raise ValueError("zoom X Y WIDTH HEIGHT, in thousandths of the screen")
        elif name in ("click", "double", "move"):
            x, y = int(words[0]), int(words[1])
            button = words[2] if len(words) > 2 else "left"
            self.machine.point(x, y)
            for _ in range({"click": 1, "double": 2, "move": 0}[name]):
                self.machine.press(button)
        elif name == "drag":
            self.machine.drag(*(int(word) for word in words[:4]))
        elif name == "scroll":
            x, y, way = int(words[0]), int(words[1]), words[2]
            notches = int(words[3]) if len(words) > 3 else 3
            self.machine.point(x, y)
            for _ in range(min(notches, LONGEST)):
                self.machine.press(f"wheel-{way}")
        elif name == "key":
            for combination in words:
                self.machine.key(combination.lower().split("+"))
        elif name == "type":
            self.machine.write(rest[:MOST_TEXT])
        elif name == "wait":
            time.sleep(min(float(words[0]), LONGEST))
        else:
            raise ValueError(f"no such command: {name}")
        return self.picture(line.strip(), crop)

    def picture(self, step, crop):
        self.shown += 1
        kept = self.folder / f"{self.shown:03}.png"
        self.machine.settle(kept)
        with open(self.folder / "steps.txt", "a", encoding="utf-8") as steps:
            steps.write(f"{self.shown:03} {step[:300]}\n")
        # Small enough that a hundred of them fit into one conversation.
        convert = ["magick", str(kept)]
        if crop:
            across, down = self.machine.size
            x, width = (part * across // 1000 for part in crop[::2])
            y, height = (part * down // 1000 for part in crop[1::2])
            convert += ["-crop", f"{width}x{height}+{x}+{y}", "+repage"]
        convert += ["-resize", "1280x800"]
        return subprocess.run([*convert, "-quality", "85", "jpeg:-"], check=True, capture_output=True).stdout


class Asked(http.server.BaseHTTPRequestHandler):
    desk = None

    def do_POST(self):
        body = self.rfile.read(min(int(self.headers.get("Content-Length", 0)), MOST_VERDICT))
        text = body.decode("utf-8", "replace")
        try:
            if self.path == "/verdict":
                (self.desk.folder / "verdict.md").write_text(text, encoding="utf-8")
                self.answer(200, "text/plain", b"The verdict is in.\n")
            elif self.path == "/stop":
                self.desk.machine.call("stop")
                self.answer(200, "text/plain", b"")
            else:
                self.answer(200, "image/jpeg", self.desk.do(text))
        except (ValueError, IndexError, KeyError, TypeError) as wrong:
            self.answer(400, "text/plain", f"Not done: {wrong}\n".encode())

    def answer(self, status, kind, body):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def address_string(self):
        return "agent"


def main():
    qmp, at, folder = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    Asked.desk = Desk(Machine(qmp), folder)
    # One request at a time: there is one mouse.
    with socketserver.UnixStreamServer(at, Asked) as server:
        os.chmod(at, 0o666)  # the agent has another account
        server.serve_forever()


if __name__ == "__main__":
    main()
