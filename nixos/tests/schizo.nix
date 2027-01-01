# Schizo mode (schizo.nix, docs/schizo-mode.md) on the image's own network
# (network.nix, adblock.nix, hypervisor.nix): with it off the host reaches a
# web server directly; turned on, the kill switch is up before anything
# else, the Tor gateway boots from the host's store, and the host's
# connections, its names and a machine's connections all reach the
# server through Tor, so the server sees a Tor exit and never the host.
# With the gateway down nothing leaves at all; the mode survives a restart
# with the kill switch up before NetworkManager; turned off, everything is
# as before.
#
# The internet here has no Tor network, so it runs one of its own: a
# directory authority and two relays, every one an exit, on Tor's testing
# network settings, the way chutney builds one. The gateway's Tor is told
# of that authority by an %include the test adds to its configuration;
# the rest of the gateway is the image's.
#
# The gateway runs under TCG: the test VM's KVM modules are kept out, as in
# machines.nix.
{ lib, hostPkgs, ... }:

let
  # The first node's address on the test's network, which is the internet's.
  internetIp = "192.168.1.1";
  # The web server, past the router: in schizo mode the LAN is out of reach,
  # also for Tor's exits. The gateway's Tor keeps 10.192.0.0/10 (tor-gateway.nix)
  # for the addresses it makes up for onions, and refuses it.
  webIp = "203.0.113.2";

  tor = import ./schizo/tor-network.nix { inherit lib hostPkgs internetIp; };
  checkSite = import ./schizo/check-site.nix { inherit hostPkgs webIp; };
in
{
  name = "losos-desktop-schizo";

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
        ../modules/schizo.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      losos.adblock.lists = lib.mkForce [ "/etc/losos-adblock/test-list" ];
      environment.etc."losos-adblock/test-list".text = "||ads.example^\n";
      # The router's resolver is the only one, and speaks plain DNS.
      losos.adblock.encryptedDns.mode = "off";

      security.pki.certificateFiles = [ checkSite.authority ];

      # The gateway's Tor knows the test network's authority instead of
      # the real ones.
      losos.serviceMachines.losos-tor-gateway.module = {
        services.tor.settings."%include" = "${tor.network}/network.conf";
        services.journald.settings.Journal.ForwardToConsole = true;
      };

      virtualisation = {
        cores = 2;
        memorySize = 2048;
      };

      environment.systemPackages = [
        pkgs.curl
        pkgs.ethtool
      ];
    };

  testScript = lib.concatStringsSep "\n" [
    ''
      import re

      gateway = "losos-service-machine-losos-tor-gateway.service"

      def via(command):
          """The address the web server saw `command`'s request come from."""
          return machine.succeed(command).strip()

      start_all()
      internet.wait_for_unit("tor-auth.service")
      machine.wait_for_unit("losos-bridge-virbr0.service")
      machine.wait_until_succeeds("nmcli -t -f IP4.DNS device show eth1 | grep -q 192.168.1.", timeout=120)
      permanent = machine.succeed("ethtool -P eth1 | awk '{print $3}'").strip()

      def diagnose():
          print(machine.execute("ip -4 addr; ip -4 route; ip -4 rule; resolvectl query web.test; curl -sv --max-time 10 http://${webIp}/ 2>&1")[1])

      with subtest("off, the host goes to the web server itself"):
          try:
              machine.wait_until_succeeds("curl -sf --max-time 10 http://web.test/", timeout=180)
          except Exception:
              diagnose()
              raise
          seen = via("curl -sf --max-time 10 http://web.test/")
          # Its own address from the router's DHCP.
          assert re.fullmatch(r"192\.168\.1\.1\d\d", seen), seen
          machine.succeed("losos-schizo | grep -qx off")
          machine.fail("nft list table inet losos-schizo")

      with subtest("on, nothing leaves but towards the gateway"):
          machine.succeed("losos-schizo on")
          machine.succeed("losos-schizo | grep -qx on")
          machine.succeed("nft list table inet losos-schizo")
          # Straight out of the network card, which a program can ask for
          # whatever the routes say: dropped at once by the kill switch.
          machine.fail("curl -sf --max-time 5 --interface eth1 http://${webIp}/")
          machine.fail("ping -c1 -W2 -I eth1 ${webIp}")
          # NetworkManager came back with a random address on the card.
          machine.wait_until_succeeds("nmcli -t -f GENERAL.STATE device show eth1 | grep -q '(connected)'", timeout=120)
          current = machine.succeed("cat /sys/class/net/eth1/address").strip()
          assert current != permanent, f"eth1 kept its own address {permanent}"
          # The gateway is no machine of anyone's: the Machines app skips it.
          machine.succeed("grep -q '<pm:service>true</' /run/losos-machines/losos-tor-gateway.xml")
    ''
    (import ./schizo/through-tor.nix {
      inherit webIp;
      names = "machine.succeed(\"grep -qx 'nameserver 10.152.152.10' /run/losos-adblock/upstreams\")";
    })
    ''
      with subtest("with the gateway down, nothing leaves at all"):
          machine.succeed(f"systemctl kill -s KILL {gateway}")
          machine.wait_until_fails(f"systemctl is-active {gateway}")
          machine.fail("curl -sf --max-time 10 http://${webIp}/")
          machine.fail("ip netns exec guest curl -sf --max-time 10 http://${webIp}/")
          machine.fail("curl -sf --max-time 10 --interface eth1 http://${webIp}/")
          machine.succeed("losos-schizo status | grep -x gateway=shut.off")

      with subtest("it stays on across a restart, the kill switch before the network"):
          machine.shutdown()
          machine.start()
          machine.wait_for_unit("losos-schizo.target")
          switch = int(machine.succeed(
              "systemctl show -P ActiveEnterTimestampMonotonic losos-schizo-kill-switch.service"
          ))
          network = int(machine.succeed(
              "systemctl show -P ExecMainStartTimestampMonotonic NetworkManager.service"
          ))
          assert 0 < switch < network, f"kill switch at {switch}, NetworkManager at {network}"
          machine.wait_for_unit(gateway)
          machine.fail("curl -sf --max-time 5 --interface eth1 http://${webIp}/")

      with subtest("off, everything is as it was"):
          machine.succeed("losos-schizo off")
          # The kill switch goes last, once the gateway has shut down.
          machine.wait_until_fails("nft list table inet losos-schizo", timeout=120)
          machine.wait_until_fails("test -e /run/losos-adblock/upstreams", timeout=60)
          machine.wait_until_fails(f"systemctl is-active {gateway}", timeout=120)
          machine.wait_until_succeeds("curl -sf --max-time 10 http://web.test/ | grep -q '^192.168.1.1'", timeout=180)
          assert machine.succeed("cat /sys/class/net/eth1/address").strip() == permanent
    ''
  ];
}
