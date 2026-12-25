# How long a Windows setup lives (windows-app-support.nix, windows-apps.nix):
# its container outlives the setup's unit, is started again when it fails,
# and is gone on with at the next sign-in when a restart or signing out cut
# the setup off, but not after Stop or once the setup gave up. macOS's
# container is made and gone on with by the same code.
#
# The setup, Podman, podman-compose and losos-app-support are the image's
# own. Windows' container is a stand-in, a web server on the app server's
# port, which fails as often as the test asks; app-windows never lists an
# app, so the setup is never through.
{ ... }:

{
  name = "losos-desktop-app-support-lifetime";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      # Under a name the setup is given, and finds downloaded. Its disk's
      # folder says how many more times it fails, and counts its starts.
      image = pkgs.dockerTools.buildImage {
        name = "registry.test/windows";
        tag = "stand-in";
        copyToRoot = [ pkgs.busybox ];
        config.Cmd = [
          "/bin/sh"
          "-c"
          ''
            cd /storage
            echo started >> starts
            trap 'exit 68' USR1
            trap 'exit 0' TERM
            fails=$(cat fails)
            if [ "$fails" -gt 0 ]; then
              echo $((fails - 1)) > fails
              echo "ERROR: The download failed."
              exit 68
            fi
            httpd -p 7180 -h /storage
            while :; do sleep 1; done
          ''
        ];
      };
    in
    {
      imports = [ ../modules/windows-apps.nix ];
      nixpkgs.overlays = [
        (import ../pkgs)
        (final: prev: {
          windows-app-support = prev.windows-app-support.override {
            image = "registry.test/windows:stand-in";
            app-windows = final.writeShellScriptBin "app-windows" "";
            libnotify = final.writeShellScriptBin "notify-send" ''echo "$@" >> "$HOME/notified"'';
            windows-app-server = final.runCommand "stand-in" { } ''
              mkdir -p $out/bin
              touch $out/bin/server.exe $out/bin/runtime.dll
            '';
          };
        })
      ];
      environment.etc."windows.tar.gz".source = image;
      environment.systemPackages = [ pkgs.busybox ];

      # A device in place of /dev/kvm, which the test's machine may lack.
      systemd.tmpfiles.rules = [ "c+ /dev/kvm 0666 root root - 1:3" ];

      # A desktop session, for as long as alice's user manager runs.
      systemd.user.targets.desktop = {
        wantedBy = [ "default.target" ];
        bindsTo = [ "graphical-session.target" ];
      };

      # People as the image has them (windows-apps.nix, the test).
      services.homed.enable = true;
      systemd.sysusers.enable = true;
      users.mutableUsers = false;
      virtualisation.memorySize = 2048;
      # The setup asks for 30 GB; the disk takes up what is written to it.
      virtualisation.diskSize = 40960;
    };

  testScript = ''
    import json

    UNIT = "windows-app-support-setup.service"
    STORAGE = "/home/alice/.local/share/windows-app-support"
    NOTE = "/home/alice/.local/state/windows-app-support/unfinished"
    RUN = "su -l alice -c 'XDG_RUNTIME_DIR=/run/user/60001 {}'"

    def alice(command):
        return machine.succeed(RUN.format(command))

    # As signing in and out does, short of the desktop: homed's home and the
    # user manager, which ends with every process of alice's.
    def sign_in():
        # At boot, lingering waits for the home's password. systemctl would
        # ask for it too, on the terminal the driver reads its answers from.
        machine.succeed("systemctl --no-ask-password stop user@60001.service")
        machine.succeed("PASSWORD=correct-horse homectl activate alice")
        machine.succeed("loginctl enable-linger alice")
        machine.succeed("systemctl --no-ask-password start user@60001.service")
        machine.wait_until_succeeds(RUN.format("systemctl --user is-active graphical-session.target"))

    def sign_out():
        machine.succeed("loginctl disable-linger alice")
        machine.wait_until_succeeds("systemctl show -P ActiveState user@60001 | grep -E '^(inactive|failed)'", timeout=300)
        machine.execute("homectl deactivate alice")

    def starts():
        return int(machine.succeed(f"cat {STORAGE}/starts 2>/dev/null | wc -l"))

    def fails(times):
        alice(f"echo {times} > {STORAGE}/fails")

    def state():
        return alice("podman inspect --format {{.State.Status}} -- Windows").strip()

    def setup():
        return alice(f"systemctl --user show --value --property=ActiveState {UNIT}").strip()

    def wait_until_up():
        # The app server's port, through what Podman runs beside the container.
        machine.wait_until_succeeds("curl -fsS http://127.0.0.1:7181/starts", timeout=300)
        assert state() == "running"

    def status():
        return json.loads(alice("windows-app-support status"))

    machine.wait_for_unit("multi-user.target")
    machine.succeed(
        "NEWPASSWORD=correct-horse homectl create alice --uid=60001 --storage=directory"
        " --enforce-password-policy=no"
    )
    sign_in()
    alice("podman load --input /etc/windows.tar.gz")
    alice(f"mkdir -p {STORAGE}")

    with subtest("a container that fails once is started again, and waited for"):
        fails(1)
        alice("windows-app-support setup")
        wait_until_up()
        assert starts() == 2, starts()
        machine.sleep(40)
        assert (setup(), status()["state"]) == ("active", "setting-up"), status()

    with subtest("the container and its restarts outlive the setup's unit"):
        alice(f"systemctl --user kill --signal=KILL {UNIT}")
        assert setup() == "failed"
        wait_until_up()
        alice("podman exec Windows kill -USR1 1")
        machine.wait_until_succeeds(f"[ $(wc -l < {STORAGE}/starts) = 3 ]", timeout=300)
        wait_until_up()

    with subtest("signing out cuts the setup off, and signing in goes on with it"):
        alice("windows-app-support setup")
        for cut_off in (sign_out, machine.crash):
            before = starts()
            machine.succeed("sync")
            cut_off()
            machine.wait_for_unit("multi-user.target")
            sign_in()
            wait_until_up()
            assert (starts(), setup()) == (before + 1, "active"), (starts(), setup())

    with subtest("Stop is not gone on with"):
        alice("windows-app-support stop")
        assert (state(), setup()) == ("exited", "inactive")
        before = starts()
        sign_out()
        sign_in()
        machine.sleep(20)
        assert (starts(), state(), setup()) == (before, "exited", "inactive")
        # Nobody was told of a failure in any of this.
        machine.fail("grep -v 'Setting up Windows' /home/alice/notified")

    with subtest("one that always fails is given up on, once"):
        fails(99)
        before = starts()
        alice("windows-app-support setup")
        machine.wait_until_succeeds("grep 'Windows stopped' /home/alice/notified", timeout=600)
        assert starts() == before + 6, starts()
        seen = status()
        assert (seen["state"], seen["detail"]) == ("failed", "The download failed."), seen
        machine.fail(f"test -e {NOTE}")

    with subtest("one that cannot start says so in a sentence"):
        alice("podman container rm -- Windows")
        machine.succeed("systemd-run httpd -f -p 127.0.0.1:7181")
        alice("windows-app-support setup")
        machine.wait_until_succeeds("grep 'could not be set up' /home/alice/notified", timeout=300)
        seen = status()
        want = "The virtual machine could not be started."
        assert (seen["state"], seen["detail"]) == ("failed", want), seen
        said = machine.fail(RUN.format("windows-app-support setup 2>&1"))
        assert said.strip().endswith(want), said
  '';
}
