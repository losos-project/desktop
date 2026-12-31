# Enhanced Assistance (modules/enhanced-assistance.nix) in a real session of
# derisk's, with a server (stand-in-model.py) that runs as Ollama does
# (assistant.nix).
#
# A request typed into the pill has to reach that server and its steps the
# desktop, Stop has to end the agent in the middle of a request, guide mode
# has to refuse input, and Whisper has to write down speech without the
# network. An account may ask both models and change neither.
#
# cage stands in for a seat and a login, as in terminal.nix: derisk runs as a
# window of it, the way it runs nested during development.
{ lib, ... }:

{
  name = "losos-desktop-enhanced-assistance";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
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
      imports = [
        ../modules/assistant.nix
        ../modules/enhanced-assistance.nix
      ];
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
      services.ollama.package = lib.mkForce (
        pkgs.writers.writePython3Bin "ollama" { } (builtins.readFile ./stand-in-model.py)
      );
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
        arrived = f"grep -q '{request}' /var/lib/ollama/asked"
        for _ in range(20):
            machine.send_chars(f"{request}\n", delay=0.1)
            try:
                machine.wait_until_succeeds(arrived, timeout=30)
                return
            except Exception:
                pass
        machine.succeed(arrived)


    AGENT = "pgrep -u alice -f 'derisk-agent enhanced-assistance'"

    # Without KVM everything takes minutes, and cage can start before udev has
    # given the display to the seat, so it is started again after that. The
    # tree names the top bar once derisk has drawn it.
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")
    machine.succeed("systemctl restart cage-tty1.service")
    machine.wait_until_succeeds(
        "runuser -u alice -- ask-derisk '{\"method\": \"tree\"}' | grep -q 'Top bar'", timeout=900
    )

    with subtest("the shortcut opens Enhanced Assistance, and derisk starts its agent"):
        machine.fail(AGENT)
        machine.send_key("meta_l-shift-spc")
        machine.wait_until_succeeds(AGENT, timeout=300)

    with subtest("a request typed into the pill reaches the model with a picture"):
        ask("draw a circle")
        machine.succeed("grep -q 'data:image/png;base64' /var/lib/ollama/asked")
        machine.screenshot("enhanced-assistance")

    with subtest("an account may ask the model, and change no model"):
        def status(request, port=11434):
            return machine.succeed(
                "runuser -u alice -- curl -s -o /dev/null -w '%{http_code}'"
                f" --max-time 800 http://localhost:{port}{request}"
            )
        assert status("/v1/models") == "200"
        assert status("/v1/chat/completions -d '{}'") == "200"
        for change in ["create", "copy", "delete -X DELETE"]:
            refused = status(f"/api/{change} -d '{{}}'")
            assert refused == "403", f"{change}: {refused}"
        machine.fail("grep -E '/api/(create|copy|delete)' /var/lib/ollama/asked")
        # A download goes on with the model's name and nothing else.
        status("/api/pull -d '{\"model\":\"qwen3:4b\",\"insecure\":true}'")
        machine.succeed("grep -Fx '/api/pull {\"model\":\"qwen3:4b\"}' /var/lib/ollama/asked")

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
        assert derisk("enhanced_assistance_start", mode="guide")["ok"]
        circle = {"kind": "circle", "x": 120.0, "y": 80.0, "radius": 20.0}
        assert derisk("overlay_set", primitives=[circle])["ok"]
        click = {"type": "click", "x": 120, "y": 80}
        refused = derisk("input", events=[click])
        assert not refused["ok"], f"guide mode must refuse input: {refused}"
        picture = derisk("screenshot", inline=True, exclude_overlay=True)
        assert picture["result"]["png_base64"]
        assert derisk("enhanced_assistance_stop")["ok"]

    with subtest("Whisper starts when spoken to and writes down what was said"):
        machine.fail("systemctl is-active enhanced-assistance-whisper-server.service")
        machine.succeed("command -v pw-record")
        said = machine.succeed(
            "curl -sf --max-time 800 -F response_format=json"
            " -F file=@/etc/jfk.wav"
            " http://127.0.0.1:8178/inference"
        )
        assert "what you can do for your country" in said, said
        machine.succeed("systemctl is-active enhanced-assistance-whisper-server.service")
        assert status("/load -F model=/etc/passwd", port=8178) == "404"
  '';
}
