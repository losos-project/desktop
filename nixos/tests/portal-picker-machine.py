# A question from the portal machine, for portal-picker.nix: what the host's
# relay does with one, without the machine. It runs `losos-portal question` as
# the person, hands it the question in a frame, and writes down what the
# session said last. The question stands for as long as its input is open.
import json
import pathlib
import struct
import subprocess
import sys

question = {"title": "Open the folder Music?", "grant": "Allow", "deny": "Deny"}
frame = json.dumps(question).encode()
asks = subprocess.Popen([sys.argv[1], "question"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
asks.stdin.write(struct.pack(">I", len(frame)) + frame)
asks.stdin.flush()
said = {}
while said.get("event") != "answer" and (length := asks.stdout.read(4)):
    said = json.loads(asks.stdout.read(struct.unpack(">I", length)[0]))
part = pathlib.Path.home() / "machine.part"
part.write_text(f"{said}\n")
part.rename(part.with_suffix(".answer"))
