# The VPN's units on the host (vpn.nix, vpn-hold.nix, docs/vpn.md), with
# libvirt and its networks real and both machines stand-ins (vpn-host.nix):
# they start the first time, every time after, and after a reboot; the file
# that holds the network machine to the VPN is there before that machine and
# for as long as a VPN is set; and `losos-vpn set` fails when sys-vpn does.
{
  name = "losos-desktop-vpn";

  node.pkgsReadOnly = false;

  nodes.host =
    { lib, ... }:
    {
      imports = [ ./vpn-host.nix ];
      environment.etc = lib.genAttrs [ "one.conf" "two.conf" ] (file: {
        text = ''
          [Interface]
          PrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=
          Address = 10.64.0.2/32
          DNS = ${if file == "one.conf" then "10.64.0.1" else "172.16.0.1, 172.16.0.2"}

          [Peer]
          PublicKey = xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=
          AllowedIPs = 0.0.0.0/0
          Endpoint = 192.0.2.1:51820
        '';
      });
    };

  testScript = ''
    held = "/run/losos-net/vpn"
    units = [
        "losos-vpn-hold",
        "losos-vpn-network",
        "losos-net-vpn",
        "losos-service-machine-sys-vpn",
    ]
    virsh = "virsh -c qemu:///system"

    def works(servers):
        for unit in units:
            host.succeed(f"systemctl is-active {unit}.service")
        for net in ["losos-vpn", "losos-vpnext"]:
            host.succeed(f"{virsh} net-info {net} | grep -Eq '^Active: +yes'")
        found = host.succeed(f"cat {held}").split()
        assert found == [w for s in servers for w in ("nameserver", s)], found
        # Anyone is told as much, and only root the rest.
        status = host.succeed("runuser -u nobody -- losos-vpn").split()
        assert status[0] != "vpn=none" and status[1:] == ["machine=running"], status
        host.succeed("losos-vpn | grep -x endpoint=192.0.2.1:51820")

    host.start()
    host.wait_for_unit("multi-user.target")
    host.wait_for_unit("losos-service-machine-sys-net.service")

    with subtest("no VPN, no hold"):
        host.fail(f"test -e {held}", "systemctl is-active losos-vpn-hold.service")
        host.succeed("losos-vpn | grep -qx vpn=none")

    with subtest("the VPN starts"):
        host.succeed("losos-vpn set mullvad < /etc/one.conf")
        works(["10.64.0.1"])

    with subtest("another provider, and the hold never lets go"):
        host.succeed(
            "systemd-run --unit=eyes sh -c"
            f" 'while :; do [ -e {held} ] || touch /run/let-go; done'"
        )
        host.succeed("losos-vpn set proton < /etc/two.conf")
        works(["172.16.0.1", "172.16.0.2"])
        host.succeed("systemctl is-active eyes.service")
        host.fail("test -e /run/let-go")

    with subtest("the VPN is on after a reboot, and told to sys-net before it starts"):
        uuid = host.succeed(f"{virsh} net-uuid losos-vpn")
        host.shutdown()
        host.start()
        host.wait_for_unit("losos-service-machine-sys-vpn.service")
        works(["172.16.0.1", "172.16.0.2"])
        host.succeed("grep -qx 'nameserver 172.16.0.1' /run/sys-net-found")
        assert host.succeed(f"{virsh} net-uuid losos-vpn") == uuid

    with subtest("a VPN that does not start is a failure, and still holds"):
        host.succeed("touch /var/lib/sys-vpn-is-broken")
        status, output = host.execute("losos-vpn set mullvad 2>&1 < /etc/one.conf")
        assert status == 1 and "did not start" in output, (status, output)
        host.succeed(f"grep -qx 'nameserver 10.64.0.1' {held}")
        output = host.succeed("losos-vpn")
        assert "vpn=mullvad" in output and "machine=stopped" in output, output
        host.fail("runuser -u nobody -- cat /var/lib/losos-vpn/tunnel.conf")

    with subtest("off, and only then the hold goes"):
        # Also when the unit that would take it away had stopped before.
        host.succeed("systemctl stop losos-vpn-hold.service", f"test -e {held}")
        host.succeed("losos-vpn off")
        host.fail(f"test -e {held}")
        for unit in units:
            host.fail(f"systemctl is-active {unit}.service")
        host.succeed("losos-vpn | grep -qx vpn=none")
  '';
}
