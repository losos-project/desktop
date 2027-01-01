# The part of the schizo mode test (../schizo.nix) with the gateway up: the host,
# its names and a machine all go through Tor, and each step says that it is
# done. `names` is where the host says who resolves its names, when it does.
{
  webIp,
  names ? "",
}:

''
  with subtest("the host reaches the web server through Tor"):
      machine.wait_for_unit(gateway)
      # The web server sees the exit, which is the internet's own Tor.
      try:
          machine.wait_until_succeeds(
              "curl -sf --max-time 60 http://${webIp}/ | grep -qx ${webIp}", timeout=2400
          )
      except Exception:
          diagnose()
          print(machine.execute(f"systemctl status {gateway}; nft list ruleset; journalctl -b -u 'losos-*' --no-pager | tail -n 80")[1])
          raise

  with subtest("names resolve through Tor, through the ad blocker"):
      ${names}
      machine.wait_until_succeeds("curl -sf --max-time 60 http://web.test/ | grep -qx ${webIp}", timeout=600)
      machine.wait_until_succeeds("systemctl start losos-adblock-update && getent ahostsv4 ads.example | grep -q '^0.0.0.0'", timeout=60)

  with subtest("each step is done, for Settings and the top bar"):
      machine.wait_until_succeeds("losos-schizo status | grep -x tor=connected", timeout=120)
      status = machine.succeed("losos-schizo status").splitlines()
      for line in ["kill-switch=on", "route=on", "gateway=running", "booted=yes", "tor-progress=100"]:
          assert line in status, f"{line} is not in {status}"
      machine.succeed(
          "systemctl show -P StatusText losos-schizo-progress.service | grep -qx 'Connected to Tor.'"
      )
      machine.wait_until_succeeds("losos-schizo check | grep -qx leaves=tor", timeout=300)

  with subtest("a machine on the machines' network goes through Tor too"):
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
