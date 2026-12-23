# Skydive (modules/skydive.nix) in a real session of derisk's, with a server
# that stands in for Ollama and answers with the same steps every time.
#
# A request typed into the pill has to reach that server and its steps the
# desktop, Stop has to end the agent in the middle of a request, guide mode
# has to refuse input, and Whisper has to write down speech without the
# network.
#
# cage stands in for a seat and a login, as in terminal.nix: derisk runs as a
# window of it, the way it runs nested during development.
{ lib, ... }:

{
  name = "losos-desktop-skydive";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      # Answers the first request at once and the second never, so that Stop
      # finds the agent waiting for it.
      model = pkgs.writers.writePython3Bin "stand-in-model" { } ''
        import json
        import pathlib
        import time
        from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

        ASKED = pathlib.Path("/tmp/asked")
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
                    log.write(asked + "\n")
                if "wait for me" in asked:
                    time.sleep(600)
                steps = json.dumps({"steps": STEPS})
                self.answer({"choices": [{"message": {"content": steps}}]})


        ThreadingHTTPServer(("127.0.0.1", 11434), Model).serve_forever()
      '';
      # One request to derisk's socket, its answer printed.
      ask = pkgs.writers.writePython3Bin "ask-derisk" { } ''
        import socket
        import sys

        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as derisk:
            derisk.settimeout(60)
            derisk.connect("/run/user/1000/derisk/agent.sock")
            derisk.sendall(sys.argv[1].encode() + b"\n")
            print(derisk.makefile().readline())
      '';
    in
    {
      imports = [ ../modules/skydive.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };
      services.cage = {
        enable = true;
        user = "alice";
        program = "${lib.getExe pkgs.derisk} session";
        environment.WLR_RENDERER = "pixman";
      };
      systemd.services.stand-in-model = {
        wantedBy = [ "multi-user.target" ];
        serviceConfig.ExecStart = lib.getExe model;
      };
      environment.etc."jfk.wav".source = "${pkgs.whisper-cpp.src}/samples/jfk.wav";
      environment.systemPackages = [
        ask
        pkgs.curl
      ];

      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 3072;
      virtualisation.cores = 2;
    };

  testScript = ''
    import json
    import shlex


    def derisk(method, **params):
        request = json.dumps({"method": method, **params})
        answer = machine.succeed(f"runuser -u alice -- ask-derisk {shlex.quote(request)}")
        return json.loads(answer)


    # Typed again until it arrives: keys pressed before the pill is drawn go
    # nowhere, and the tree leaves it out, so nothing says when that is.
    def ask(request):
        arrived = f"grep -q '{request}' /tmp/asked"
        for _ in range(20):
            machine.send_chars(f"{request}\n", delay=0.1)
            try:
                machine.wait_until_succeeds(arrived, timeout=30)
                return
            except Exception:
                pass
        machine.succeed(arrived)


    AGENT = "pgrep -u alice -f 'derisk-agent skydive'"

    # Without KVM everything takes minutes, and cage can start before udev has
    # given the display to the seat, so it is started again after that. The
    # tree names the top bar once derisk has drawn it.
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_until_succeeds(
        "runuser -u alice -- ask-derisk '{\"method\": \"tree\"}' | grep -q 'Top bar'", timeout=900
    )

    with subtest("the shortcut opens Skydive, and derisk starts its agent"):
        machine.fail(AGENT)
        machine.send_key("meta_l-shift-spc")
        machine.wait_until_succeeds(AGENT, timeout=300)

    with subtest("a request typed into the pill reaches the model with a picture"):
        ask("draw a circle")
        machine.succeed("grep -q 'data:image/png;base64' /tmp/asked")
        machine.screenshot("skydive")

    with subtest("Stop ends the agent while the model is still thinking"):
        machine.send_key("meta_l-shift-spc")
        machine.wait_until_fails(AGENT, timeout=120)
        machine.send_key("meta_l-shift-spc")
        machine.wait_until_succeeds(AGENT, timeout=300)
        ask("wait for me")
        machine.send_key("esc", delay=0.1)
        machine.send_key("esc", delay=0.1)
        machine.wait_until_fails(AGENT, timeout=120)

    with subtest("guide mode draws, and refuses input"):
        assert derisk("skydive_start", mode="guide")["ok"]
        circle = {"kind": "circle", "x": 120.0, "y": 80.0, "radius": 20.0}
        assert derisk("overlay_set", primitives=[circle])["ok"]
        click = {"type": "click", "x": 120, "y": 80}
        refused = derisk("input", events=[click])
        assert not refused["ok"], f"guide mode must refuse input: {refused}"
        picture = derisk("screenshot", inline=True, exclude_overlay=True)
        assert picture["result"]["png_base64"]
        assert derisk("skydive_stop")["ok"]

    with subtest("Whisper starts when spoken to and writes down what was said"):
        machine.fail("systemctl is-active skydive-whisper-server.service")
        machine.succeed("command -v pw-record")
        said = machine.succeed(
            "curl -sf --max-time 800 -F response_format=json"
            " -F file=@/etc/jfk.wav"
            " http://127.0.0.1:8178/inference"
        )
        assert "what you can do for your country" in said, said
        machine.succeed("systemctl is-active skydive-whisper-server.service")
  '';
}
