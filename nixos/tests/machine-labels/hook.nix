# What the machine-labels test checks of the hook itself (../machine-labels.nix):
# cards it never named, machines that stop, and a machine's unit running it.
{ internetAddress, lan }:

''
  keeper = "busctl --timeout=120 call org.losos.Machines /org/losos/Machines org.losos.Machines"

  with subtest("a card no hook named is red"):
      reaches("unknown", "${internetAddress}")
      not_reaches("unknown", "${lan}")
      not_reaches("unknown", blue_ip)
      not_reaches("blue", unknown_ip)

  with subtest("a port without a hook binding stays blocked"):
      machine.succeed(
          "ip netns add untouched",
          "ip link add lab-untouched type veth peer name eth0 netns untouched",
          "ip link set lab-untouched master virbr0 up",
          "ip -n untouched link set lo up",
          f"ip -n untouched link set eth0 address {macs['untouched']}",
          "ip -n untouched link set eth0 up",
      )
      machine.fail("ip netns exec untouched dhcp-once")
      machine.fail(f"grep -i {macs['untouched']} /var/lib/losos-machine-network/leases")

  with subtest("a machine that stops leaves its label"):
      hook("blue2", "release", definition("blue", port="lab-blue2"))
      machine.fail("nft list set bridge losos-machine-labels blue | grep -q lab-blue2")
      not_reaches("blue", blue2_ip)

  # dnsmasq empties its lease file, which starts the refresh, and only then
  # writes it. Each wait puts that at another moment.
  with subtest("a lease written while the bindings are refreshed is bound"):
      record = "/var/lib/losos-machine-network/leases"
      binding = "nft list map bridge losos-machine-labels arp4 | grep -q lab-green"
      machine.succeed(f"cp {record} /tmp/leases")
      for wait in ["0.02", "0.05", "0.08", "0.12", "0.16", "0.2"]:
          machine.succeed(f": > {record}")
          machine.wait_until_fails(binding, timeout=30)
          machine.wait_until_succeeds(
              "systemctl show -P ActiveState losos-machine-labels-leases.service | grep -qx inactive",
              timeout=30,
          )
          machine.succeed(
              f"exec 3>{record}; echo >&3; sleep {wait}; cat /tmp/leases >&3"
          )
          machine.wait_until_succeeds(binding, timeout=10)

  with subtest("a real machine's unit runs the hook"):
      machine.succeed(
          "cat > /tmp/idle.xml <<'EOF'\n"
          "<domain type='kvm'><name>idle</name><memory unit='MiB'>64</memory><vcpu>1</vcpu>"
          "<metadata><pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>"
          "<pm:label>purple</pm:label></pm:machine></metadata>"
          "<os><type arch='x86_64' machine='q35'>hvm</type></os>"
          "<devices><interface type='network'><source network='default'/><model type='virtio'/></interface>"
          "</devices></domain>\n"
          "EOF",
          f"{keeper} Define s \"$(cat /tmp/idle.xml)\"",
          f"{keeper} Start s idle",
      )
      port = machine.succeed("grep -o 'vnet[0-9a-f]*' /run/losos-machines/idle.xml | head -n 1").strip()
      machine.wait_until_succeeds(f"nft list set bridge losos-machine-labels purple | grep -q '\"{port}\"'", timeout=60)
      machine.succeed(f"nft list set bridge losos-machine-labels trusted | grep -q '\"{port}\"'")
      # Reloading puts the running machines back, and nothing else.
      machine.succeed("systemctl reload losos-machine-labels")
      machine.succeed(f"nft list set bridge losos-machine-labels purple | grep -q '\"{port}\"'")
      machine.fail("nft list set bridge losos-machine-labels blue | grep -q lab-blue")
      machine.succeed(f"{keeper} PowerOff s idle")
      machine.wait_until_fails(f"nft list set bridge losos-machine-labels purple | grep -q '\"{port}\"'", timeout=60)

  with subtest("a removed table is back with the next machine"):
      machine.succeed("nft delete table bridge losos-machine-labels")
      machine.succeed(f"{keeper} Start s idle")
      machine.wait_until_succeeds("nft list set bridge losos-machine-labels purple | grep -q vnet", timeout=60)
      machine.succeed(f"{keeper} PowerOff s idle")
''
