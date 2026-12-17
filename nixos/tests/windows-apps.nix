# Windows app support's containers (windows-apps.nix, docs/windows-apps.md):
# a person in systemd-homed's UID range gets rootless Podman from the
# image's subordinate IDs, and runs a container from a compose file through
# Podman and podman-compose, the commands the app and its setup run. Root
# gets no Podman.
#
# Windows itself needs KVM and Microsoft's download, so the container here
# is a small image built offline, loaded into the person's own store.
{ ... }:

{
  name = "losos-desktop-windows-apps";

  # windows-app-support from the OS's overlay: the derivation the image
  # builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/windows-apps.nix ];
      # What the app and its setup run beside Podman.
      environment.systemPackages = [ pkgs.podman-compose ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      # People as the image has them (accounts.nix, base.nix): homed's,
      # made after boot, with system users from systemd-sysusers, which
      # leaves /etc/subuid and /etc/subgid to the module. NixOS's own users
      # script would rewrite both with ranges of its own.
      services.homed.enable = true;
      systemd.sysusers.enable = true;
      users.mutableUsers = false;

      environment.etc."windows-apps-test/image.tar".source = pkgs.dockerTools.buildImage {
        name = "localhost/test";
        tag = "latest";
        copyToRoot = [ pkgs.busybox ];
        config.Cmd = [
          "sleep"
          "infinity"
        ];
      };
      environment.etc."windows-apps-test/compose.yml".text = ''
        services:
          test:
            image: localhost/test:latest
            container_name: test
            network_mode: none
      '';

      virtualisation.memorySize = 2048;
    };

  testScript = ''
    def alice(command):
        return machine.succeed(
            f"su -l alice -c 'XDG_RUNTIME_DIR=/run/user/60001 {command}'"
        )

    machine.wait_for_unit("multi-user.target")
    # homed's first person, who gets its first UID, signed in so that
    # their user manager and runtime directory are there.
    machine.succeed(
        "NEWPASSWORD=correct-horse homectl create alice --uid=60001 --storage=directory"
        " --enforce-password-policy=no"
    )
    machine.succeed("PASSWORD=correct-horse homectl activate alice")
    machine.succeed("loginctl enable-linger alice")
    machine.wait_for_unit("user@60001.service")

    with subtest("root has no Podman"):
        out = machine.fail("podman info 2>&1")
        assert "rootless only" in out, out
        machine.fail("systemctl is-active podman.socket")

    with subtest("a person's Podman maps their containers onto their subordinate IDs"):
        uid_map = alice("podman unshare cat /proc/self/uid_map")
        assert "100000" in uid_map and "65536" in uid_map, uid_map

    with subtest("a person runs a container from a compose file"):
        compose = "podman-compose --file /etc/windows-apps-test/compose.yml"
        names = "podman ps --all --format {{.Names}}"
        state = "podman inspect --format {{.State.Status}} -- test"
        alice("podman load --quiet < /etc/windows-apps-test/image.tar")
        assert "podman-compose version" in alice("podman-compose --version")
        alice(f"{compose} up --detach")
        assert alice(names).split() == ["test"]
        assert alice(state).strip() == "running"
        alice("podman container stop -- test")
        assert alice(state).strip() == "exited"
        alice(f"{compose} down")
        assert alice(names).split() == []
  '';
}
