# Schizo mode on a PC whose host had to keep its network card
# (network-machine-links.nix), as most virtual machines do: Tor's own
# connections come back from the network machine to leave by that card, so
# the kill switch has to let them through, and nothing else. And the card
# gets a random address, as the network machine's own cards do.
#
# A network namespace on losos-wan0 stands in for the network machine, which
# does not boot here (vpn-host.nix). ./schizo.nix is the test with real ones.
{ lib, ... }:

let
  inherit (import ../modules/network-addresses.nix) wan;
  webIp = "203.0.113.2";
in
{
  name = "losos-desktop-schizo-kept-card";

  node.pkgsReadOnly = false;

  nodes.internet = import ./schizo/internet.nix {
    inherit webIp;
    network = null;
    relay = null;
    relays = { };
  };

  nodes.host =
    { pkgs, ... }:
    {
      imports = [
        ./dhcp-only.nix
        ./vpn-host.nix
        ../modules/schizo.nix
      ];
      environment.systemPackages = [
        pkgs.curl
        pkgs.ethtool
      ];
      systemd.services.losos-service-machine-losos-tor-gateway.serviceConfig = lib.mkForce {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${pkgs.coreutils}/bin/true";
      };
    };

  testScript = ''
    fetch = "curl -sf --max-time 5 http://${webIp}/"

    def address():
        return host.succeed("cat /sys/class/net/eth1/address").strip()

    def machine_gets_out():
        """The network machine reaches the web by the host's card."""
        host.wait_until_succeeds(f"ip netns exec net {fetch} | grep '^192.168.1.1'", timeout=60)

    start_all()
    internet.wait_for_unit("dnsmasq.service")
    internet.wait_for_unit("nginx.service")
    host.wait_for_unit("multi-user.target")
    host.wait_for_unit("losos-network-links.service")
    host.wait_until_succeeds("ip -4 addr show eth1 | grep -q 192.168.1.1", timeout=60)
    permanent = host.succeed("ethtool -P eth1 | awk '{print $3}'").strip()

    host.succeed(
        "ip netns add net",
        "ip link add net-wan type veth peer name wan0 netns net",
        "ip link set net-wan master ${wan.bridge} up",
        "ip -n net addr add ${wan.machine}/${toString wan.prefix} dev wan0",
        "ip -n net link set wan0 up",
        "ip -n net route add default via ${wan.host}",
    )

    with subtest("off, the network machine goes out by the host's card"):
        machine_gets_out()
        assert address() == permanent

    with subtest("on, it still does, for Tor, and nothing else does"):
        host.succeed("losos-schizo on")
        host.succeed("nft list table inet losos-schizo")
        machine_gets_out()
        host.fail(f"{fetch} --interface eth1")
        # Whoever else is on that bridge.
        host.succeed("ip -n net addr add 10.139.1.9/24 dev wan0")
        host.fail(f"ip netns exec net {fetch} --interface 10.139.1.9")

    with subtest("on, the card has an address of its own making"):
        assert address() != permanent, f"eth1 kept {permanent}"

    with subtest("on, each step says how far it is"):
        status = host.succeed("losos-schizo status").splitlines()
        for line in ["mode=on", "kill-switch=on", "route=on", "gateway=running", "booted=no", "tor=connecting"]:
            assert line in status, f"{line} is not in {status}"
        # And the same to whoever follows the unit, which needs no password.
        host.succeed(
            # Read to the end: closing the pipe early fails what writes to it.
            "runuser -u nobody -- losos-schizo status | grep -x tor=connecting",
            "runuser -u nobody -- systemctl show -P StatusText losos-schizo-progress.service"
            " | grep -qxF 'Connecting to Tor (0% complete).'",
        )
        host.succeed("losos-schizo check | grep -x leaves=nowhere")

    with subtest("off, everything is as it was"):
        host.succeed("losos-schizo off")
        host.wait_until_fails("nft list table inet losos-schizo", timeout=60)
        machine_gets_out()
        assert address() == permanent
        host.succeed("losos-schizo status | grep -x tor=off")
        host.fail("systemctl is-active losos-schizo-progress.service")
  '';
}
