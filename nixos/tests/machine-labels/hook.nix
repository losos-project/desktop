# What the machine-labels test checks of the hook itself (../machine-labels.nix):
# cards it never named, machines that stop, and libvirt running it.
{ internetAddress, lan }:

''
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
      machine.fail(f"virsh net-dhcp-leases default --mac {macs['untouched']} | grep -q ipv4")

  with subtest("a machine that stops leaves its label"):
      hook("blue2", "release", definition("blue", port="lab-blue2"))
      machine.fail("nft list set bridge losos-machine-labels blue | grep -q lab-blue2")
      not_reaches("blue", blue2_ip)

  # libvirt opens its record of the leases for writing, which starts the
  # refresh, and only then replaces it. Each wait puts that at another moment.
  with subtest("a lease written while the bindings are refreshed is bound"):
      record = "/var/lib/libvirt/dnsmasq/virbr0.status"
      binding = "nft list map bridge losos-machine-labels arp4 | grep -q lab-green"
      machine.succeed(f"cp {record} /tmp/leases")
      for wait in ["0.02", "0.05", "0.08", "0.12", "0.16", "0.2"]:
          machine.succeed(f"echo '[]' > {record}.new && mv {record}.new {record}")
          machine.wait_until_fails(binding, timeout=30)
          machine.wait_until_succeeds(
              "systemctl show -P ActiveState losos-machine-labels-leases.service | grep -qx inactive",
              timeout=30,
          )
          machine.succeed(
              f"cp /tmp/leases {record}.new; : >> {record}; sleep {wait}; mv {record}.new {record}"
          )
          machine.wait_until_succeeds(binding, timeout=10)

  with subtest("libvirt runs the hook for a real machine"):
      machine.succeed(
          "cat > /tmp/idle.xml <<'EOF'\n"
          "<domain type='qemu'><name>idle</name><memory unit='MiB'>64</memory><vcpu>1</vcpu>"
          "<metadata><pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>"
          "<pm:label>purple</pm:label></pm:machine></metadata>"
          "<os><type arch='x86_64'>hvm</type></os>"
          "<devices><interface type='network'><source network='default'/><model type='virtio'/></interface>"
          "<graphics type='vnc' autoport='yes' listen='127.0.0.1'/></devices></domain>\n"
          "EOF",
          "virsh define /tmp/idle.xml",
          "virsh start idle",
      )
      port = machine.succeed("virsh domiflist idle | awk '/default/ {print $1}'").strip()
      machine.wait_until_succeeds(f"nft list set bridge losos-machine-labels purple | grep -q '\"{port}\"'", timeout=60)
      machine.succeed(f"nft list set bridge losos-machine-labels trusted | grep -q '\"{port}\"'")
      # Reloading puts the running machines back, and nothing else.
      machine.succeed("systemctl reload losos-machine-labels")
      machine.succeed(f"nft list set bridge losos-machine-labels purple | grep -q '\"{port}\"'")
      machine.fail("nft list set bridge losos-machine-labels blue | grep -q lab-blue")
      machine.succeed("virsh destroy idle")
      machine.wait_until_fails(f"nft list set bridge losos-machine-labels purple | grep -q '\"{port}\"'", timeout=60)

  with subtest("a removed table is back with the next machine"):
      machine.succeed("nft delete table bridge losos-machine-labels")
      machine.succeed("virsh start idle")
      machine.wait_until_succeeds("nft list set bridge losos-machine-labels purple | grep -q vnet", timeout=60)
      machine.succeed("virsh destroy idle")
''
