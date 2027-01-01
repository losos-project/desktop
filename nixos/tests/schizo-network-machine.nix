# Schizo mode as the image runs it: the network machine routes for the host
# (network-machine.nix), the Tor gateway is behind it, and both boot. The host
# has no IOMMU, so it keeps its network card, as most virtual machines and
# many PCs do, and Tor's own connections leave by that card.
#
# ./schizo.nix is the mode without the network machine, and says how the
# test's internet has a Tor network; ./schizo-kept-card.nix is the quick test
# of what the host lets out. Both machines run under TCG, as in machines.nix.
{ lib, hostPkgs, ... }:

let
  internetIp = "192.168.1.1";
  webIp = "203.0.113.2";

  tor = import ./schizo/tor-network.nix { inherit lib hostPkgs internetIp; };
  checkSite = import ./schizo/check-site.nix { inherit hostPkgs webIp; };
in
{
  name = "losos-desktop-schizo-network-machine";

  node.pkgsReadOnly = false;

  nodes.internet.imports = [
    checkSite.module
    (import ./schizo/internet.nix {
      inherit webIp;
      inherit (tor) network relay relays;
    })
  ];

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ./dhcp-only.nix
        ./emulated-guests.nix
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/hypervisor.nix
        ../modules/service-machines.nix
        ../modules/busybox-guests.nix
        ../modules/busybox-host-kernel.nix
        ../modules/passthrough.nix
        ../modules/vm-call.nix
        ../modules/network-machine.nix
        ../modules/schizo.nix
      ];
      # The OS's overlay without its patched GTK and Qt, which nothing here
      # draws with and which would only be built again for the test.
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

      losos.adblock.lists = lib.mkForce [ "/etc/losos-adblock/test-list" ];
      environment.etc."losos-adblock/test-list".text = "||ads.example^\n";
      losos.adblock.encryptedDns.mode = "off";
      security.pki.certificateFiles = [ checkSite.authority ];

      losos.serviceMachines.losos-tor-gateway.module = {
        services.tor.settings."%include" = "${tor.network}/network.conf";
        services.journald.settings.Journal.ForwardToConsole = true;
      };

      virtualisation = {
        cores = 4;
        memorySize = 3072;
      };
      environment.systemPackages = [
        pkgs.curl
        pkgs.ethtool
      ];
    };

  testScript = lib.concatStringsSep "\n" [
    ''
      net = "losos-service-machine-sys-net.service"
      gateway = "losos-service-machine-losos-tor-gateway.service"

      def diagnose():
          print(machine.execute(
              "losos-schizo status; ip -4 addr; ip -4 route show table all; ip -4 rule; nft list ruleset;"
              f" journalctl -b --no-pager -n 100 -u {net} -u {gateway}"
          )[1])

      def address():
          return machine.succeed("cat /sys/class/net/eth1/address").strip()

      def leaves_by_the_card():
          """The host goes out through the network machine, by its own card."""
          machine.wait_until_succeeds(
              "curl -sf --max-time 10 http://web.test/ | grep '^192.168.1.1'", timeout=300
          )

      start_all()
      internet.wait_for_unit("tor-auth.service")
      machine.wait_for_unit(net, timeout=600)
      machine.wait_until_succeeds("ping -c1 -W2 10.139.0.1", timeout=900)

      with subtest("off, the host goes out through the network machine"):
          try:
              leaves_by_the_card()
          except Exception:
              diagnose()
              raise
          permanent = machine.succeed("ethtool -P eth1 | awk '{print $3}'").strip()

      with subtest("on, nothing leaves but towards the gateway"):
          machine.succeed("losos-schizo on")
          machine.fail("curl -sf --max-time 5 --interface eth1 http://${webIp}/")
          machine.wait_until_succeeds("ip -4 addr show eth1 | grep -q 192.168.1.1", timeout=120)
          assert address() != permanent, f"eth1 kept its own address {permanent}"
    ''
    (import ./schizo/through-tor.nix { inherit webIp; })
    ''
      with subtest("with the gateway down, nothing leaves at all"):
          machine.succeed(f"systemctl stop {gateway}")
          machine.fail("curl -sf --max-time 10 http://${webIp}/")
          machine.succeed("losos-schizo status | grep -x gateway=shut.off")
          machine.wait_until_succeeds(
              "systemctl show -P StatusText losos-schizo-progress.service | grep -q '^Not connected: '", timeout=60
          )

      with subtest("off, everything is as it was"):
          machine.succeed("losos-schizo off")
          machine.wait_until_fails("nft list table inet losos-schizo", timeout=120)
          leaves_by_the_card()
          assert address() == permanent
    ''
  ];
}
