# Windows app support's containers (windows-apps.nix, docs/windows-apps.md):
# a person in systemd-homed's UID range gets rootless Podman from the
# image's subordinate IDs, and runs a container from a compose file through
# Podman and podman-compose, the commands the app and its setup run. Root
# gets no Podman.
#
# Windows itself needs KVM and Microsoft's download, so the container here
# is a small image, downloaded with losos-container-pull from a registry on
# the test's router. That network goes away in the middle of the download,
# and the container has to reach the router through Podman's own network,
# as dockur does to fetch Windows.
{ ... }:

{
  name = "losos-desktop-windows-apps";

  # windows-app-support from the OS's overlay: the derivation the image
  # builds.
  node.pkgsReadOnly = false;

  # The router: DHCP, DNS, a web page, and a registry with the image, whose
  # one layer takes about half a minute at the speed the test gives it.
  nodes.lan =
    { config, pkgs, ... }:
    let
      address = config.networking.primaryIPAddress;
      image = pkgs.dockerTools.buildImage {
        name = "test";
        copyToRoot = [
          pkgs.busybox
          (pkgs.runCommand "ballast" { } "mkdir $out; head -c 32M /dev/urandom > $out/ballast")
        ];
        config.Cmd = [
          "sleep"
          "infinity"
        ];
      };
    in
    {
      networking.firewall.enable = false;
      services.dnsmasq = {
        enable = true;
        resolveLocalQueries = false;
        settings = {
          address = [ "/lan.test/${address}" ];
          interface = "eth1";
          dhcp-range = "192.168.1.100,192.168.1.200";
        };
      };
      services.dockerRegistry = {
        enable = true;
        listenAddress = "0.0.0.0";
      };
      systemd.services.web = {
        wantedBy = [ "multi-user.target" ];
        script = "exec ${pkgs.python3}/bin/python3 -m http.server --directory /etc/web 80";
      };
      environment.etc."web/index.html".text = "hello from the router";
      environment.etc."image.tar.gz".source = image;
      environment.systemPackages = [ pkgs.skopeo ];
    };

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ./dhcp-only.nix
        ../modules/network.nix
        ../modules/windows-apps.nix
      ];
      # What the app and its setup run beside Podman.
      environment.systemPackages = [
        pkgs.podman-compose
        pkgs.losos-container-pull
      ];
      virtualisation.containers.registries.settings.registry = [
        {
          location = "registry.lan.test:5000";
          insecure = true;
        }
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      # People as the image has them (accounts.nix, base.nix): homed's,
      # made after boot, with system users from systemd-sysusers, which
      # leaves /etc/subuid and /etc/subgid to the module. NixOS's own users
      # script would rewrite both with ranges of its own.
      services.homed.enable = true;
      systemd.sysusers.enable = true;
      users.mutableUsers = false;

      environment.etc."windows-apps-test/compose.yml".text = ''
        services:
          test:
            image: registry.lan.test:5000/test:latest
            container_name: test
            cap_add: [ NET_ADMIN ]
            ports: [ "127.0.0.1:7181:7180" ]
      '';

      virtualisation.memorySize = 2048;
    };

  testScript = ''
    import json

    def alice(command):
        return machine.succeed(
            f"su -l alice -c 'XDG_RUNTIME_DIR=/run/user/60001 {command}'"
        )

    start_all()
    lan.wait_for_unit("docker-registry.service")
    lan.succeed(
        "skopeo --insecure-policy copy --dest-tls-verify=false"
        " docker-archive:/etc/image.tar.gz docker://localhost:5000/test:latest"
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

    image = "registry.lan.test:5000/test:latest"
    pull = f"losos-container-pull {image} /home/alice/state"

    with subtest("a download outlasts a network that goes away"):
        machine.wait_until_succeeds("curl -fsS http://lan.test/", timeout=120)
        lan.succeed("tc qdisc add dev eth1 root tbf rate 8mbit burst 32kbit latency 400ms")
        machine.succeed(
            f"systemd-run --unit=pull --uid=alice --setenv=HOME=/home/alice --setenv=XDG_RUNTIME_DIR=/run/user/60001"
            f" --setenv=PATH=/run/wrappers/bin:/run/current-system/sw/bin --property=RemainAfterExit=yes {pull}"
        )
        machine.wait_until_succeeds("test $(du -sm /home/alice/state/pull | cut -f1) -ge 4", timeout=120)
        lan.succeed("systemctl stop dnsmasq docker-registry")
        machine.wait_until_succeeds("journalctl -u pull | grep -q 'cannot be reached; waiting'", timeout=300)
        lan.succeed("systemctl start docker-registry dnsmasq")
        machine.wait_until_succeeds("systemctl show -P SubState pull | grep -qx exited", timeout=600)
        alice(f"podman image exists {image}")
        machine.fail("test -e /home/alice/state/pull -o -e /home/alice/state/problem")

    with subtest("a person runs a container from a compose file"):
        compose = "podman-compose --file /etc/windows-apps-test/compose.yml"
        names = "podman ps --all --format {{.Names}}"
        state = "podman inspect --format {{.State.Status}} -- test"
        assert "podman-compose version" in alice("podman-compose --version")
        alice(f"{compose} up --detach")
        assert alice(names).split() == ["test"]
        assert alice(state).strip() == "running"
        # Out through Podman's own network, by name, as dockur's download is.
        page = alice("podman exec test wget -qO- http://lan.test/")
        assert "hello from the router" in page, page
        alice("podman container stop -- test")
        assert alice(state).strip() == "exited"
        alice(f"{compose} down")
        assert alice(names).split() == []

    with subtest("the Windows app hears how the setup is going"):
        # A file in place of /dev/kvm, whose node is there without KVM and
        # then can't be opened. Nothing here starts a virtual machine.
        machine.succeed("rm -f /dev/kvm && install -m 0666 /dev/null /dev/kvm")
        def status():
            return json.loads(alice("windows-app-support status"))
        assert status()["state"] == "new", status()
        # dockur's page of its progress, in a container of its name.
        page = '<p class="loading">Downloading Windows 11 (45.5%)</p>'
        machine.succeed(f"mkdir /srv/shm && echo '{page}' > /srv/shm/msg.html")
        alice(
            "podman run --detach --name Windows --network none"
            f" --volume /srv/shm:/run/shm:ro {image}"
        )
        seen = status()
        assert (seen["state"], seen["percent"]) == ("setting-up", 45.5), seen
        assert seen["steps"][seen["step"]] == "Download Windows", seen
        alice("podman container stop --time 1 -- Windows")
        assert status()["state"] == "failed", status()
  '';
}
