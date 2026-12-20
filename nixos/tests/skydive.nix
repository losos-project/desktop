# Skydive NixOS VM test (modules/skydive.nix): verifies local-only
# inference and voice environment wiring, PipeWire capture availability,
# and derisk's live IPC Skydive protocol (start, overlay_set, Guide-mode
# input gating, exclude_overlay screenshot, and stop).
{ ... }:

{
  name = "losos-desktop-skydive";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      ipcProbe = pkgs.writers.writePython3Bin "skydive-ipc-probe" { } ''
        import json
        import socket
        import sys

        sock_path = sys.argv[1]

        def call(payload):
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.settimeout(15)
                s.connect(sock_path)
                s.sendall((json.dumps(payload) + "\n").encode())
                data = b""
                while not data.endswith(b"\n"):
                    chunk = s.recv(65536)
                    if not chunk:
                        break
                    data += chunk
                return json.loads(data.decode())

        assert call({"method": "skydive_start", "mode": "guide"})["ok"] is True
        overlay = call({
            "method": "overlay_set",
            "primitives": [
                {"kind": "circle", "x": 120.0, "y": 80.0, "radius": 20.0, "label": "Target"}
            ],
        })
        assert overlay["ok"] is True

        blocked = call({
            "method": "input",
            "events": [{"type": "click", "x": 120, "y": 80}],
        })
        assert blocked["ok"] is False, f"guide mode must reject input: {blocked}"

        shot = call({"method": "screenshot", "inline": True, "exclude_overlay": True})
        assert shot["ok"] is True
        assert shot["result"].get("png_base64"), "missing inline PNG screenshot"

        assert call({"method": "skydive_stop"})["ok"] is True
        assert call({"method": "tree"})["ok"] is True
      '';
    in
    {
      imports = [ ../modules/skydive.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      losos.skydive = {
        enable = true;
        inference.model = "qwen2.5vl:7b";
        voice.enable = true;
      };

      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };

      environment.systemPackages = [
        pkgs.derisk
        pkgs.derisk.agent
        ipcProbe
      ];

      virtualisation.qemu.options = [ "-vga none -device virtio-gpu-pci" ];
      hardware.graphics.enable = true;
      virtualisation.memorySize = 2048;
    };

  testScript = ''
    machine.wait_for_unit("multi-user.target")
    machine.succeed("udevadm settle")

    with subtest("local-only inference and voice environment variables are exported"):
        env_out = machine.succeed("su - alice -c 'env'")
        assert "DERISK_SKYDIVE_LOCAL_URL=http://127.0.0.1:11434/v1" in env_out
        assert "DERISK_SKYDIVE_MODEL=qwen2.5vl:7b" in env_out
        assert "DERISK_SKYDIVE_STT_URL=http://127.0.0.1:8178/inference" in env_out
        assert "DERISK_SKYDIVE_STT_MODEL=whisper-base.en" in env_out
        machine.succeed("command -v pw-record")

    with subtest("derisk live IPC enforces Skydive overlay, Guide gating, clean screenshot, and stop"):
        machine.succeed(
            "su - alice -c 'mkdir -p /run/user/1000/derisk && "
            "XDG_RUNTIME_DIR=/run/user/1000 derisk --socket /run/user/1000/derisk/agent.sock "
            ">/tmp/derisk.log 2>&1 &'"
        )
        machine.wait_until_succeeds("test -S /run/user/1000/derisk/agent.sock", timeout=60)
        machine.succeed("su - alice -c 'skydive-ipc-probe /run/user/1000/derisk/agent.sock'")
  '';
}
