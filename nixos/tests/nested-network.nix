# LosOS as a virtual machine of someone else's libvirt: virt-manager or GNOME
# Boxes, whose default network is 192.168.122.0/24 with its router and DNS
# server at 192.168.122.1 (libvirt.nix, "The default network's addresses").
#
# libvirt in LosOS would give its default network the same addresses. If the
# machines were on them, 192.168.122.1 would be the host's own bridge and
# no longer the router the host gets its network from.
#
# The network machine and the Flatpak machine are network namespaces with
# their cards where libvirt would plug them, as in machine-labels.nix, so
# nothing has to boot a guest inside a guest.
{ lib, ... }:

let
  addresses = import ../modules/network-addresses.nix;
  outerRouter = "192.168.122.1";
  # Past the outer router: Flathub, as far as the Flatpak machine can tell.
  web = "198.51.100.1";
in
{
  name = "losos-desktop-nested-network";

  node.pkgsReadOnly = false;

  # virt-manager's host: libvirt's default network, and the internet.
  nodes.outer =
    { pkgs, ... }:
    {
      networking.firewall.enable = false;
      networking.interfaces.eth1.ipv4.addresses = lib.mkForce [
        {
          address = outerRouter;
          prefixLength = 24;
        }
        {
          address = web;
          prefixLength = 32;
        }
      ];
      services.dnsmasq = {
        enable = true;
        resolveLocalQueries = false;
        settings = {
          address = [ "/web.test/${web}" ];
          interface = "eth1";
          dhcp-range = "192.168.122.100,192.168.122.200";
        };
      };
      systemd.services.web = {
        wantedBy = [ "multi-user.target" ];
        script = ''
          mkdir -p /srv && echo "hello from outside" > /srv/index.html
          exec ${pkgs.python3}/bin/python3 -m http.server --directory /srv 80
        '';
      };
    };

  nodes.host =
    { pkgs, ... }:
    {
      imports = [
        ./dhcp-only.nix
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/libvirt.nix
        ../modules/machine-labels.nix
        ../modules/service-machines.nix
        ../modules/busybox-guests.nix
        ../modules/busybox-host-kernel.nix
        ../modules/passthrough.nix
        ../modules/vm-call.nix
        ../modules/network-machine.nix
      ];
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

      # The stand-in below has its links, which the test starts.
      systemd.services.losos-service-machine-sys-net.enable = false;

      boot.blacklistedKernelModules = [
        "kvm_intel"
        "kvm_amd"
      ];
      virtualisation.memorySize = 2048;

      environment.systemPackages = [
        pkgs.curl
        pkgs.dnsmasq
        pkgs.dnsutils
        pkgs.losos-machine-labels
        (pkgs.writeShellScriptBin "dhcp-once" ''
          exec ${pkgs.busybox}/bin/udhcpc -i eth0 -n -q -t 5 -s ${pkgs.writeShellScript "lease" ''
            [ "$1" = bound ] || exit 0
            ${pkgs.iproute2}/bin/ip addr add "$ip/$mask" dev "$interface"
            ${pkgs.iproute2}/bin/ip route add default via "$router"
            echo "$dns" > /run/flatpak-dns
          ''}
        '')
      ];
    };

  testScript = ''
    start_all()
    outer.wait_for_unit("dnsmasq.service")
    outer.wait_for_unit("web.service")
    host.wait_for_unit("losos-machine-labels.service")
    host.wait_for_unit("libvirt-defaults.service")
    host.succeed("systemctl start losos-network-links.service")
    host.wait_until_succeeds("ip -4 addr show eth1 | grep -q 'inet 192.168.122.'", timeout=120)
    mine = host.succeed("ip -4 -o addr show eth1 | grep -o 'inet [0-9.]*' | cut -d' ' -f2").strip()

    # The network machine's two cards, its address towards the host, its
    # router and its forwarder, asking the servers the host was given.
    host.succeed(
        "ip netns add sys-net",
        "ip link add sn-up type veth peer name up0 netns sys-net",
        "ip link add sn-wan type veth peer name wan0 netns sys-net",
        "ip link set sn-up master ${addresses.up.bridge} up",
        "ip link set sn-wan master ${addresses.wan.bridge} up",
        "ip -n sys-net link set lo up",
        "ip -n sys-net addr add ${addresses.up.machine}/${toString addresses.up.prefix} dev up0",
        "ip -n sys-net addr add ${addresses.wan.machine}/${toString addresses.wan.prefix} dev wan0",
        "ip -n sys-net link set up0 up",
        "ip -n sys-net link set wan0 up",
        "ip -n sys-net route add default via ${addresses.wan.host}",
        "ip netns exec sys-net sysctl -w net.ipv4.ip_forward=1",
        "ip netns exec sys-net nft 'table ip nat { chain p { type nat hook postrouting priority srcnat; oifname wan0 masquerade; }; }'",
    )
    host.wait_until_succeeds("grep -qx 'nameserver ${outerRouter}' /run/losos-net/upstreams", timeout=60)
    host.succeed(
        "ip netns exec sys-net dnsmasq --conf-file=/dev/null --no-hosts --no-resolv"
        " --bind-interfaces --listen-address=${addresses.up.machine} --server=${outerRouter}"
    )

    with subtest("the network machine reaches the router's DNS and the internet"):
        host.wait_until_succeeds("ip netns exec sys-net curl -fsS --max-time 5 http://${web}/", timeout=60)
        answer = host.succeed("ip netns exec sys-net dig +short +tries=2 +time=3 @${outerRouter} web.test").strip()
        assert answer == "${web}", answer

    with subtest("the machines have a network of their own"):
        host.succeed("ip -4 addr show virbr0 | grep -q 'inet ${addresses.machines}.1/24'")

    with subtest("the router can find the host"):
        # Its card's address, that is: the host answers a ping through the
        # network machine, which does not pass it on.
        outer.succeed("ip neigh flush dev eth1")
        outer.execute(f"ping -c1 -W4 {mine}")
        outer.succeed(f"ip neigh show {mine} dev eth1 | grep -q lladdr")

    with subtest("the host is online"):
        host.wait_until_succeeds("curl -fsS --max-time 5 http://web.test/", timeout=60)

    with subtest("a machine gets an address, a name's address and the page behind it"):
        mac = "52:54:00:00:00:01"
        definition = (
            "<domain type='qemu'><name>flatpak</name><metadata>"
            "<pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>"
            "<pm:label>purple</pm:label></pm:machine></metadata>"
            f"<devices><interface type='network'><mac address='{mac}'/>"
            "<source network='default' bridge='virbr0'/><target dev='fp0'/></interface></devices></domain>"
        )
        host.succeed(
            f"echo \"{definition}\" | losos-machine-labels hook flatpak started begin -",
            "ip netns add flatpak",
            "ip link add fp0 type veth peer name eth0 netns flatpak",
            "ip link set fp0 master virbr0 up",
            f"ip -n flatpak link set eth0 address {mac}",
            "ip -n flatpak link set lo up",
            "ip -n flatpak link set eth0 up",
            "ip netns exec flatpak dhcp-once",
        )
        host.wait_until_succeeds("ip netns exec flatpak dig +short +tries=1 +time=3 @$(cat /run/flatpak-dns) web.test | grep -qx ${web}", timeout=60)
        host.wait_until_succeeds("ip netns exec flatpak curl -fsS --max-time 5 http://${web}/", timeout=60)
  '';
}
