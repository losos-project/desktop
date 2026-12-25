# The part of the schizo mode test (../schizo.nix) with the gateway up: the host,
# its names and a machine all go through Tor.
{ webIp }:

''
  with subtest("the host reaches the web server through Tor"):
      machine.wait_until_succeeds(f"{virsh} domstate losos-tor-gateway | grep -qx running")
      # The web server sees the exit, which is the internet's own Tor.
      try:
          machine.wait_until_succeeds(
              "curl -sf --max-time 60 http://${webIp}/ | grep -qx ${webIp}", timeout=2400
          )
      except Exception:
          diagnose()
          print(machine.execute(f"{virsh} dominfo losos-tor-gateway; nft list ruleset; journalctl -b -u 'losos-*' --no-pager | tail -n 80; tail -n 80 /var/log/libvirt/qemu/losos-tor-gateway-console.log")[1])
          raise

  with subtest("names resolve through Tor, through the ad blocker"):
      machine.succeed("grep -qx 'nameserver 10.152.152.10' /run/losos-adblock/upstreams")
      machine.wait_until_succeeds("curl -sf --max-time 60 http://web.test/ | grep -qx ${webIp}", timeout=600)
      machine.wait_until_succeeds("systemctl start losos-adblock-update && getent ahostsv4 ads.example | grep -q '^0.0.0.0'", timeout=60)
      machine.succeed("losos-schizo status | grep -qx tor=connected")

  with subtest("a machine on libvirt's network goes through Tor too"):
      # A network namespace on virbr0 stands in for a machine.
      machine.succeed(
          "ip netns add guest",
          "ip link add vnet-test type veth peer name eth0 netns guest",
          "ip link set vnet-test master virbr0 up",
          "ip -n guest addr add 10.139.122.50/24 dev eth0",
          "ip -n guest link set eth0 up",
          "ip -n guest route add default via 10.139.122.1",
      )
      machine.wait_until_succeeds(
          "ip netns exec guest curl -sf --max-time 60 http://${webIp}/ | grep -qx ${webIp}", timeout=600
      )
''
