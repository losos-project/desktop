"""Stands in for Ollama: answers with the same steps every time.

Run as `ollama serve` in the service's own folder, where it writes down
what it was asked. A request that says "wait for me" waits.
"""
import json
import pathlib
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ASKED = pathlib.Path("asked")
STEPS = [
    {"step": "overlay_set", "status": "Looking", "primitives": [
        {"kind": "circle", "x": 500, "y": 500, "radius": 30}
    ]},
    {"step": "done", "summary": "Finished"},
]


class Model(BaseHTTPRequestHandler):
    def answer(self, body):
        body = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.answer({"data": [{"id": "qwen3-vl:4b-instruct"}]})

    def do_POST(self):
        size = int(self.headers["Content-Length"])
        asked = self.rfile.read(size).decode()
        with ASKED.open("a") as log:
            log.write(f"{self.path} {asked}\n")
        if "wait for me" in asked:
            time.sleep(600)
        steps = json.dumps({"steps": STEPS})
        self.answer({"choices": [{"message": {"content": steps}}]})

    do_DELETE = do_POST


ThreadingHTTPServer(("127.0.0.1", 11434), Model).serve_forever()
