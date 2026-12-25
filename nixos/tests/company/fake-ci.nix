# A stand-in for the box's Mesh CI as lososd relays it to a joined
# computer: a job the test puts in /var/lib/fake-ci/queued.json is handed
# out once, and every report is kept, one JSON line each.
{ pkgs, directoryToken }:

pkgs.writers.writePython3 "fake-mesh-ci" { flakeIgnore = [ "E501" ]; } ''
  import json
  import os
  import time
  from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

  DIR = "/var/lib/fake-ci"
  TOKEN = "Bearer ${directoryToken}"


  class Handler(BaseHTTPRequestHandler):
      def answer(self, code, body=None):
          data = json.dumps(body).encode() if body is not None else b""
          self.send_response(code)
          self.send_header("Content-Type", "application/json")
          self.send_header("Content-Length", str(len(data)))
          self.end_headers()
          self.wfile.write(data)

      def do_POST(self):
          length = int(self.headers.get("Content-Length") or 0)
          body = self.rfile.read(length)
          if self.headers.get("Authorization") != TOKEN:
              return self.answer(401, {"error": "nobody"})
          if self.path == "/api/directory/jobs/claim":
              queued = os.path.join(DIR, "queued.json")
              for _ in range(4):
                  if os.path.exists(queued):
                      with open(queued) as f:
                          job = json.load(f)
                      os.remove(queued)
                      return self.answer(200, job)
                  time.sleep(0.5)
              return self.answer(204)
          if self.path == "/api/directory/jobs/report":
              with open(os.path.join(DIR, "reports.jsonl"), "a") as f:
                  f.write(body.decode() + "\n")
              return self.answer(200, {"stop": False})
          self.answer(404, {"error": "not found"})


  ThreadingHTTPServer(("127.0.0.1", 8099), Handler).serve_forever()
''
