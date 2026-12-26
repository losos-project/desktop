# What leaves by a network card while a VPN or an edge is set (losos-netd's
# guard.rs, vpn.rs and edge_run.rs): what is on the PC's own network, and
# nothing else, whatever range that network says its lease is for and
# whatever becomes of the tunnel. And in schizo mode, what leaves with and
# without the Tor gateway's link.
#
# sys-net is a network namespace with the real losos-netd, firewall and
# udhcpc in it, between four more: the host, a cafe whose router also has
# the internet's addresses, sys-vpn and the Tor gateway. An nft counter for
# each address says what arrived where.
{ lib, ... }:

let
  addresses = import ../modules/network-addresses.nix;
  vpnAddresses = import ../modules/vpn-addresses.nix;
  schizoAddresses = import ../modules/schizo-addresses.nix;
  web = "198.51.100.1";
in
{
  name = "losos-desktop-tunnel-guard";

  node.pkgsReadOnly = false;

  nodes.host =
    { config, pkgs, ... }:
    {
      imports = [ ./vpn-host.nix ];
      environment.systemPackages = [
        pkgs.dnsmasq
        pkgs.nftables
        pkgs.losos-netd
        (lib.hiPrio (pkgs.writeShellScriptBin "udhcpc" ''exec ${pkgs.busybox}/bin/udhcpc "$@"''))
        # sys-net's own configuration, less its disk and the programs it runs.
        (pkgs.runCommand "netd-conf" { } ''
          mkdir -p $out/share
          sed '/^state-disk /d; /^run /d; s|^host .*|host /run/told|' \
            ${config.losos.busyboxGuests.sys-net.files."/etc/losos-netd.conf"} > $out/share/netd.conf
        '')
      ];
      environment.pathsToLink = [ "/share" ];
    };

  testScript = ''
    import time

    host.wait_for_unit("multi-user.target")

    def ns(name, *commands):
        for command in commands:
            host.succeed(f"ip netns exec {name} {command}")

    def cable(a, a_name, b, b_name, mac=""):
        mac = f"address {mac}" if mac else ""
        host.succeed(f"ip link add {a_name} netns {a} type veth peer name {b_name} {mac} netns {b}")
        ns(a, f"ip link set {a_name} up")
        # losos-netd may have found it, renamed it and set it up by now.
        host.execute(f"ip netns exec {b} ip link set {b_name} up")

    def plug_vpn():
        cable("vpn", "inside", "net", "x1", "${addresses.vpn.mac}")
        ns("vpn", "ip addr add ${vpnAddresses.inside.vpn}/24 dev inside")

    def plug_tor():
        cable("tor", "inside", "net", "x2", "${addresses.tor.mac}")
        ns("tor", "ip addr add ${schizoAddresses.inside.gateway}/${toString schizoAddresses.inside.prefix} dev inside")

    def arrived(name, address):
        """How many packets for `address` reached `name` since last asked."""
        out = host.succeed(f"ip netns exec {name} nft reset counters table ip seen")
        lines = [line.split() for line in out.splitlines()]
        at = next(i for i, w in enumerate(lines) if w[:2] == ["counter", "to_" + address.replace(".", "_")])
        return int(lines[at + 1][1])

    def send(address):
        ns("pc", f"sh -c 'echo > /dev/udp/{address}/9'")

    def lease(address, mask, router):
        ns("cafe", "ip addr flush dev lan", f"ip addr add {router} dev lan")
        host.execute("kill $(cat /run/cafe.pid)")
        ns(
            "cafe",
            "dnsmasq --conf-file=/dev/null --port=0 --user=root --pid-file=/run/cafe.pid"
            " --interface=lan --bind-interfaces --no-ping --dhcp-authoritative"
            f" --dhcp-leasefile=/run/cafe-leases --dhcp-range={address},{address},{mask}",
        )
        ns("net", "udhcpc -i eth0 -n -q -f -s /run/losos-netd/dhcp-hook")

    everyone = ["${web}", "203.0.113.9", "192.168.1.1", "${addresses.up.host}"]
    for name in ["net", "pc", "cafe", "vpn", "tor"]:
        host.succeed(f"ip netns add {name}")
        ns(name, "ip link set lo up")
    cable("pc", "eth0", "net", "x0", "${addresses.up.mac}")
    ns("pc", "ip addr add ${addresses.up.host}/24 dev eth0", "ip route add default via ${addresses.up.machine}")
    cable("cafe", "lan", "net", "eth0")
    for name in ["cafe", "vpn", "tor"]:
        counters = " ".join(f"counter to_{a.replace('.', '_')} {{ }};" for a in everyone)
        rules = " ".join(f"ip daddr {a} counter name to_{a.replace('.', '_')};" for a in everyone)
        ns(name, f"nft 'table ip seen {{ {counters} chain c {{ type filter hook prerouting priority -300; {rules} }}; }}'")
    # The cafe answers for every address, as the one who runs it can.
    for address in everyone[:2] + everyone[3:]:
        ns("cafe", f"ip addr add {address}/32 dev lo")
    # The internet as the VPN has it: it answers the host.
    ns("vpn", "ip addr add ${web}/32 dev lo")
    plug_vpn()

    host.succeed("mkdir -p /run/told", "echo 'nameserver 10.64.0.1' > /run/told/vpn")
    netd = "systemd-run --unit=netd --setenv=PATH=/run/current-system/sw/bin ip netns exec net losos-netd daemon /run/current-system/sw/share/netd.conf"
    host.succeed(netd)
    host.wait_until_succeeds("ip netns exec net ip route show table 154 | grep -q '^default via'")

    with subtest("a home network's printer is in reach, and the rest goes through the VPN"):
        lease("192.168.1.50", "255.255.255.0", "192.168.1.1/24")
        send("192.168.1.1")
        send("${web}")
        assert arrived("cafe", "192.168.1.1") == 1
        assert arrived("cafe", "${web}") == 0
        assert arrived("vpn", "${web}") == 1

    with subtest("a network is not local because its lease says so"):
        for address, mask, router in [
            ("203.0.113.5", "255.255.255.0", "203.0.113.1/24"),
            ("198.51.100.5", "128.0.0.0", "198.51.100.254/1"),
        ]:
            lease(address, mask, router)
            send("203.0.113.9")
            assert arrived("cafe", "203.0.113.9") == 0, address
            assert arrived("vpn", "203.0.113.9") == 1, address

    with subtest("a lease over the host's own link is not handed the host's answers"):
        lease("10.139.0.66", "255.255.255.128", "10.139.0.65/25")
        # Loose, as network-machine.nix sets them.
        ns("net", "sysctl -qw net.ipv4.conf.all.rp_filter=2 net.ipv4.conf.up0.rp_filter=2")
        # Nothing listens there, so the VPN's side refuses, and that is the answer.
        ns("pc", "timeout 2 sh -c 'echo > /dev/tcp/${web}/9' || true")
        assert arrived("vpn", "${web}") > 0
        assert arrived("cafe", "${addresses.up.host}") == 0

    with subtest("sys-vpn's link comes and goes, and nothing goes around it"):
        lease("192.168.1.50", "255.255.255.0", "192.168.1.1/24")
        host.succeed("systemd-run --unit=sender --setenv=PATH=/run/current-system/sw/bin ip netns exec pc sh -c 'while :; do echo > /dev/udp/${web}/9; sleep 0.01; done'")
        for _ in range(3):
            ns("net", "ip link del vpn0")
            time.sleep(1.5)
            plug_vpn()
            host.wait_until_succeeds("ip netns exec net ip route show table 154 | grep -q '^default via'")
        host.succeed("systemctl is-active sender.service")
        assert arrived("cafe", "${web}") == 0

    with subtest("off, the network is the way out again"):
        host.succeed("rm /run/told/vpn")
        host.wait_until_succeeds("! ip netns exec net ip rule | grep -q '^149:'")
        time.sleep(1)
        assert arrived("cafe", "${web}") > 0

    with subtest("schizo mode holds without the gateway's link, and works each time it is back"):
        host.succeed("touch /run/told/schizo")
        host.wait_until_succeeds("ip netns exec net ip rule | grep -q '^152:'", timeout=30)
        arrived("cafe", "${web}")
        for _ in range(2):
            plug_tor()
            host.wait_until_succeeds("ip netns exec net ip route show table 152 | grep -q '^default via'", timeout=30)
            time.sleep(1)
            assert arrived("tor", "${web}") > 0
            ns("net", "ip link del ${addresses.tor.link}")
            time.sleep(1.5)
        assert arrived("cafe", "${web}") == 0
        host.succeed("rm /run/told/schizo")
        host.wait_until_succeeds("! ip netns exec net ip rule | grep -q '^152:'", timeout=30)

    with subtest("an edge holds from the first packet, before its tunnel is up"):
        host.succeed("systemctl stop netd.service")
        # As sys-net starts: nothing is forwarded until losos-netd says so.
        ns("net", "nft 'flush ruleset; table ip off { chain f { type filter hook forward priority 0; policy drop; }; }'")
        host.succeed("printf 'id x\\ntoken y\\nurl https://edge.invalid\\n' > /run/told/edge")
        time.sleep(1)
        arrived("cafe", "${web}")
        host.succeed(netd)
        host.wait_until_succeeds("ip netns exec net ip rule | grep -q '^151:'")
        time.sleep(3)
        assert arrived("cafe", "${web}") == 0
        lease("203.0.113.5", "255.255.255.0", "203.0.113.1/24")
        send("203.0.113.9")
        assert arrived("cafe", "203.0.113.9") == 0
  '';
}
