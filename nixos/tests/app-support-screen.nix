# A guest's own screen (losos-app-support, screen.rs), which asks for no
# password: its person's programs reach it in Podman's network, no other
# account of the PC does, and a container from when it had a port on
# 127.0.0.1 is made again without one (container-close.nix), its storage as
# it was.
#
# Podman and podman-compose are the image's own. The guest is a stand-in, web
# servers on the ports of the screen and of the app server.
{ ... }:

{
  name = "losos-desktop-app-support-screen";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/windows-apps.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      environment.etc."guest.tar.gz".source = pkgs.dockerTools.buildImage {
        name = "registry.test/guest";
        tag = "stand-in";
        copyToRoot = [ pkgs.busybox ];
        config.Cmd = [
          "/bin/sh"
          "-c"
          "cd /storage; echo started >> starts; httpd -p 7180; exec httpd -f -p 5900"
        ];
      };
      # As the setup of an earlier image wrote it.
      environment.etc."compose.yml".text = builtins.toJSON {
        name = "windows-app-support";
        services.windows = {
          image = "registry.test/guest:stand-in";
          container_name = "Windows";
          ports = [
            "127.0.0.1::8006"
            "127.0.0.1:7181:7180"
          ];
          volumes = [ "/home/alice/storage:/storage" ];
        };
      };
      environment.systemPackages = [
        pkgs.losos-container-close
        pkgs.podman-compose
      ];

      # People as the image has them (windows-apps.nix, the test).
      services.homed.enable = true;
      systemd.sysusers.enable = true;
      users.mutableUsers = false;
      virtualisation.memorySize = 2048;
    };

  testScript = ''
    import json

    STATE = "/home/alice/.local/state/windows-app-support"
    COMPOSE = f"podman-compose --in-pod=false --file {STATE}/compose.yml"
    CLOSE = "losos-container-close windows-app-support Windows"
    RUN = "su -l alice -c 'XDG_RUNTIME_DIR=/run/user/60001 {}'"

    def alice(command):
        return machine.succeed(RUN.format(command))

    def ports():
        return alice("podman port Windows")

    machine.wait_for_unit("multi-user.target")
    machine.succeed(
        "NEWPASSWORD=correct-horse homectl create alice --uid=60001 --storage=directory"
        " --enforce-password-policy=no"
    )
    machine.succeed("PASSWORD=correct-horse homectl activate alice")
    machine.succeed("loginctl enable-linger alice")
    machine.wait_for_unit("user@60001.service")
    alice("podman load --input /etc/guest.tar.gz")
    alice(f"mkdir -p storage {STATE}")
    alice(f"cp /etc/compose.yml {STATE}/")
    alice(f"{COMPOSE} up --detach")
    assert "8006/tcp" in ports()

    with subtest("only the person's own programs reach the screen"):
        networks = "podman inspect --format \"{{json .NetworkSettings.Networks}}\" -- Windows"
        [network] = json.loads(alice(networks)).values()
        address = network["IPAddress"]
        # By its store path: there is another /run in there.
        curl = machine.succeed("readlink -f $(command -v curl)").strip()
        get = f"{curl} --max-time 10 -fsS http://{address}:5900/starts"
        machine.wait_until_succeeds(RUN.format(f"podman unshare --rootless-netns {get}"), timeout=60)
        machine.fail(get)
        machine.fail(RUN.format(get))

    with subtest("a container that runs, or whose Windows would be wiped, is left alone"):
        alice(CLOSE)
        assert "8006/tcp" in ports()
        alice("podman container stop --time 1 -- Windows")
        was = alice("podman inspect --format {{.Id}} -- Windows")
        alice(CLOSE)
        assert alice("podman inspect --format {{.Id}} -- Windows") == was

    with subtest("one that is installed and stopped is made again without the port"):
        alice("touch storage/windows.boot storage/data.img")
        alice(CLOSE)
        assert alice("podman inspect --format {{.State.Status}} -- Windows").strip() == "created"
        alice("podman container start -- Windows")
        assert "8006/tcp" not in ports()
        machine.wait_until_succeeds("curl -fsS http://127.0.0.1:7181/data.img", timeout=60)
        assert machine.succeed("wc -l < /home/alice/storage/starts").strip() == "2"
  '';
}
