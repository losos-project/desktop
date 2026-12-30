# The machine-labels test's helpers (../machine-labels.nix): the definition
# a machine's unit gives the hook, and a network namespace that stands in for a machine.
''
  def definition(label=None, template=None, port="vnet0", mac=None):
      inside = ""
      if label:
          inside += f"<pm:label>{label}</pm:label>"
      if template:
          inside += f"<pm:template name='{template}' digest='d'/>"
      metadata = (
          "<pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>"
          + inside + "</pm:machine>"
      ) if inside else ""
      return (
          f"<domain type='qemu'><name>m</name><metadata>{metadata}</metadata>"
          f"<devices><interface type='network'><mac address='{mac or mac_for(label or port)}'/>"
          f"<source network='default' bridge='virbr0'/>"
          f"<target dev='{port}'/></interface></devices></domain>"
      )

  macs = {
      "red": "52:54:00:00:00:01",
      "blue": "52:54:00:00:00:02",
      "blue2": "52:54:00:00:00:03",
      "green": "52:54:00:00:00:04",
      "boxes": "52:54:00:00:00:05",
      "unknown": "52:54:00:00:00:06",
      "untouched": "52:54:00:00:00:07",
  }

  def mac_for(name):
      return macs.get(name, "52:54:00:00:00:ff")

  def hook(name, operation, xml):
      machine.succeed(f"echo \"{xml}\" | losos-machine-labels hook {name} {operation} begin -")

  # A stand-in machine: a namespace whose card's host end is `port`,
  # on virbr0, using the lease dnsmasq gives its MAC.
  def stand_in(name, port, mac):
      machine.succeed(
          f"ip netns add {name}",
          f"ip link add {port} type veth peer name eth0 netns {name}",
          f"ip link set {port} master virbr0 up",
          f"ip -n {name} link set lo up",
          f"ip -n {name} link set eth0 address {mac}",
          f"ip -n {name} link set eth0 up",
          f"ip netns exec {name} dhcp-once",
      )
      lease = f"grep -i ' {mac} ' /var/lib/losos-machine-network/leases | cut -d' ' -f3"
      machine.wait_until_succeeds(f"{lease} | grep -q .", timeout=30)
      address = machine.succeed(lease).strip()
      assert address.startswith('10.139.122.'), address
      machine.wait_until_succeeds(
          f"nft list map bridge losos-machine-labels arp4 | grep -q '\"{port}\" . {mac.lower()} . {address} : accept'",
          timeout=30,
      )
      machine.succeed(
          f"ip -n {name} addr add {address}/24 dev eth0",
          f"ip -n {name} route add default via 10.139.122.1",
      )
      return address

  def reaches(name, address):
      machine.succeed(f"ip netns exec {name} ping -c1 -W3 {address}")

  def not_reaches(name, address):
      machine.fail(f"ip netns exec {name} ping -c1 -W3 {address}")
''
