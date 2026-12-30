# QEMU is a user of each machine's own (service-machine-unit.nix), and every
# machine of the OS's own that is handed a folder of the host's still starts and
# can read it: sys-vpn its tunnel, the Tor gateway the edge and its state disk, the eID machine the eID
# klient, and sys-bluetooth its pairings, which it also writes. Disks and
# pairings an older LosOS left as root's are theirs.
#
# What the machines do once they run is their own tests'; here each only has to
# be started, which is when QEMU opens its folders and disks. sys-net is a
# stand-in. machines.nix asks the same of machines a person makes, and
# portal-machine.nix of the portal machine.
{
  name = "losos-desktop-qemu-user";

  node.pkgsReadOnly = false;

  nodes.host = {
    imports = [
      ./emulated-guests.nix
      ./sys-net-stand-in.nix
      ../modules/network.nix
      ../modules/adblock.nix
      ../modules/hypervisor.nix
      ../modules/service-machines.nix
      ../modules/busybox-guests.nix
      ../modules/busybox-host-kernel.nix
      ../modules/passthrough.nix
      ../modules/vm-call.nix
      ../modules/network-machine.nix
      ../modules/files-machine.nix
      ../modules/peripherals.nix
      ../modules/vpn.nix
      ../modules/schizo.nix
      ../modules/edge-exit-chain.nix
      ../modules/eid-signin.nix
      ({ pkgs, ... }: { environment.systemPackages = [ pkgs.qemu-utils ]; })
    ];
    # The OS's overlay without its patched GTK and Qt, which nothing here
    # draws with (service-machines.nix does the same).
    nixpkgs.overlays = [
      (
        final: prev:
        removeAttrs (import ../pkgs final prev) [
          "gtk3"
          "gtk4"
          "qt5"
          "qt6"
        ]
      )
    ];

    environment.etc."vpn.conf".text = ''
      [Interface]
      PrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=
      Address = 10.64.0.2/32
      DNS = 10.64.0.1

      [Peer]
      PublicKey = xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=
      AllowedIPs = 0.0.0.0/0
      Endpoint = 192.0.2.1:51820
    '';

    virtualisation = {
      cores = 4;
      memorySize = 3072;
      diskSize = 4096;
    };
  };

  testScript = builtins.readFile ./unit-machine.py + ''


    def starts(name, cid=None):
        unit = f"losos-service-machine-{name}.service"
        try:
            host.succeed(f"systemctl start {unit}")
            runs_by_itself(host, name, cid)
        except Exception:
            print(host.execute(f"journalctl -b --no-pager -n 40 -u {unit}")[1])
            raise
        folders_are_readable(host, name)


    def stops(name):
        # At once: a machine still booting listens to no shutdown.
        unit = f"losos-service-machine-{name}.service"
        host.succeed(f"systemctl kill -s KILL {unit}", f"systemctl stop {unit}")
        has_ended(host, name)


    pairings = "/var/lib/losos-peripherals/bluetooth"
    state = "/var/lib/losos-service-machines/losos-tor-gateway"

    host.start()
    host.wait_for_unit("multi-user.target")
    host.wait_for_unit("losos-service-machine-sys-net.service")

    with subtest("a machine of an older LosOS, whose QEMU was root, is brought along"):
        host.succeed(
            f"install -d -m 0700 -o root -g root {state} {pairings}/00:11",
            f"qemu-img create -q -f qcow2 {state}/state.qcow2 256M",
            f"install -m 0600 /dev/null {pairings}/00:11/info",
            "systemd-tmpfiles --create",
        )
        owners = host.succeed(f"find {pairings} -printf '%u:%m\n'").split()
        assert owners == ["losos-vm-sys-bluetooth:700"] * 2 + ["losos-vm-sys-bluetooth:600"], owners

    with subtest("sys-bluetooth starts, and its pairings are QEMU's to write"):
        starts("sys-bluetooth", 4111)
        host.succeed(f"runuser -u losos-vm-sys-bluetooth -- touch {pairings}/00:11/info")
        stops("sys-bluetooth")

    with subtest("sys-vpn starts, and its tunnel file is no one else's"):
        host.succeed("losos-vpn set mullvad < /etc/vpn.conf")
        starts("sys-vpn")
        host.succeed("runuser -u losos-vm-sys-vpn -- cat /run/losos-vpn/tunnel.conf | grep -q PrivateKey")
        host.fail("runuser -u nobody -- cat /run/losos-vpn/tunnel.conf")
        host.succeed("losos-vpn off")

    with subtest("the Tor gateway starts with an edge set, on the state disk it had"):
        host.succeed("install -D -m 0600 /dev/null /var/lib/losos-edge/account", "losos-schizo on")
        starts("losos-tor-gateway")
        edge = "/run/losos-schizo/edge/edge.json"
        assert host.succeed(f"stat -c %U:%G:%a {edge}").strip() == "root:losos-vm-losos-tor-gateway:640"
        host.succeed(f"runuser -u losos-vm-losos-tor-gateway -- cat {edge} | grep -q pending")
        host.fail(f"runuser -u nobody -- cat {edge}")
        # What `losos-schizo status` asks, as anyone.
        host.succeed(f"runuser -u nobody -- test -e {edge}")
        host.succeed(f"stat -c %U {state}/state.qcow2 | grep -qx losos-vm-losos-tor-gateway")
        host.fail(f"runuser -u nobody -- cat {state}/state.qcow2")
        host.succeed("losos-schizo off")

    with subtest("the eID machine starts with the eID klient, once there is one"):
        host.fail("systemctl is-active losos-service-machine-losos-eid.service")
        host.succeed(
            "install -d -m 0755 /var/lib/private/losos-eid/app",
            "echo klient > /var/lib/private/losos-eid/app/AppRun",
            "touch /var/lib/private/losos-eid/ready",
        )
        host.wait_for_unit("losos-service-machine-losos-eid.service")
        starts("losos-eid")
        host.succeed("runuser -u losos-vm-losos-eid -- cat /run/losos-eid-klient/app/AppRun | grep -qx klient")
        host.fail("touch /run/losos-eid-klient/app/AppRun")
        host.fail("runuser -u losos-vm-losos-eid -- ls /var/lib/private")
  '';
}
