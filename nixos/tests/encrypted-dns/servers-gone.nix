# The encrypted DNS test once the encrypted servers are gone
# (../encrypted-dns.nix): strict or not, on an open network and behind a portal.
''
  with subtest("strict, with the encrypted servers gone, lookups fail and nothing leaves in plain text"):
      mode("strict")
      before = plain()
      machine.succeed("resolvectl flush-caches")
      machine.fail("getent ahostsv4 strict.test")
      assert plain() == before, "strict encrypted DNS fell back to plain DNS"

  with subtest("on, on an open network that blocks encrypted DNS, lookups still fail"):
      mode("on")
      machine.succeed("resolvectl flush-caches")
      machine.fail("getent ahostsv4 open.test")
      machine.succeed("journalctl -u losos-adblock --no-pager | grep -q 'network=Open'")
      assert not asked_in_plain("open.test"), "encrypted DNS fell back to plain DNS on an open network"

  with subtest("on, behind a captive portal, names come from the network's server"):
      router.succeed("echo 'Sign in to the Wi-Fi' > /srv/check_network_status.txt")
      machine.wait_until_succeeds("resolvectl flush-caches; test \"$(getent ahostsv4 portal.test | head -n1 | cut -d' ' -f1)\" = 192.168.1.77", timeout=60)
      machine.succeed("journalctl -u losos-adblock --no-pager | grep -q 'network=Portal'")

  with subtest("strict, behind the same portal, lookups still fail"):
      mode("strict")
      machine.succeed("resolvectl flush-caches")
      machine.fail("getent ahostsv4 strict2.test")
      assert not asked_in_plain("strict2.test")
      router.succeed("echo 'NetworkManager is online' > /srv/check_network_status.txt")

  with subtest("off, the network answers"):
      mode("off")
      assert lookup("off.test") == "192.168.1.77"

  with subtest("on again, with the servers back, names come over HTTPS"):
      router.succeed("systemctl start coredns.service")
      router.wait_for_open_port(443)
      mode("on")
      machine.wait_until_succeeds("resolvectl flush-caches; test \"$(getent ahostsv4 back.test | head -n1 | cut -d' ' -f1)\" = 10.0.0.42", timeout=60)
''
