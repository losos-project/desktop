# The machine-labels test's red guest forging another's addresses
# (../machine-labels.nix): ARP, IP and IPv6 neighbours.
''
  with subtest("a red guest cannot claim another guest's ARP address"):
      blue_mac = macs["blue"]
      forged = (
          "import socket,struct; "
          "s=socket.socket(socket.AF_PACKET,socket.SOCK_RAW); s.bind(('eth0',0)); "
          f"src=bytes.fromhex('{macs['red'].replace(':', ''')}'); "
          f"sha=bytes.fromhex('{macs['red'].replace(':', ''')}'); "
          f"spa=socket.inet_aton('{blue_ip}'); "
          "tha=b'\\x00'*6; tpa=socket.inet_aton('10.139.122.1'); "
          "s.send(b'\\xff'*6+src+b'\\x08\\x06'+"
          "struct.pack('!HHBBH',1,0x0800,6,4,1)+sha+spa+tha+tpa)"
      )
      machine.succeed(f"ip netns exec red python3 -c \"{forged}\"")
      machine.wait_until_succeeds(
          f"ip neigh show to {blue_ip} dev virbr0 | grep -i {blue_mac}",
          timeout=5,
      )

  with subtest("a red guest cannot learn another guest's MAC with IP traffic"):
      forged = (
          "import socket,struct; "
          "s=socket.socket(socket.AF_PACKET,socket.SOCK_RAW); s.bind(('eth0',0)); "
          f"src=bytes.fromhex('{macs['blue'].replace(':', ''')}'); "
          "dst=b'\\xff'*6; "
          "ip=struct.pack('!BBHHHBBH4s4s',0x45,0,28,0,0,64,17,0,"
          "socket.inet_aton('10.139.122.20'),socket.inet_aton('203.0.113.1')); "
          "udp=struct.pack('!HHHH',12345,9,8,0); "
          "s.send(dst+src+b'\\x08\\x00'+ip+udp)"
      )
      machine.succeed(f"ip netns exec red python3 -c \"{forged}\"")
      machine.wait_until_succeeds(
          f"bridge fdb get {blue_mac} br virbr0 | grep -q 'dev lab-blue'",
          timeout=5,
      )

  with subtest("a red guest cannot poison the IPv6 neighbor cache"):
      target = "2001:db8::2"
      # libvirt turns IPv6 off on a bridge it has no IPv6 address for.
      machine.succeed("sysctl -w net.ipv6.conf.virbr0.disable_ipv6=0")
      machine.succeed(
          f"ip -6 neigh replace {target} lladdr {macs['blue']} nud reachable dev virbr0"
      )
      forged = (
          "import socket,struct\n"
          "src=socket.inet_pton(socket.AF_INET6,'fe80::5054:ff:fe00:1')\n"
          f"target=socket.inet_pton(socket.AF_INET6,'{target}')\n"
          "dst=socket.inet_pton(socket.AF_INET6,'ff02::1')\n"
          "payload=struct.pack('!BBHI',136,0,0,0x20000000)+target+"
          "b'\\x02\\x01'+bytes.fromhex('"
          f"{macs['red'].replace(':', ''')}"
          "')\n"
          "pseudo=src+dst+struct.pack('!I3xB',len(payload),58)\n"
          "data=pseudo+payload\n"
          "if len(data)%2: data+=b'\\x00'\n"
          "words=struct.unpack('!%dH'%(len(data)//2),data)\n"
          "total=sum(words)\n"
          "while total>>16: total=(total&0xffff)+(total>>16)\n"
          "checksum=(~total)&0xffff\n"
          "icmp=payload[:2]+struct.pack('!H',checksum)+payload[4:]\n"
          "ip=struct.pack('!IHBB',6<<28,len(icmp),58,255)+src+dst\n"
          "s=socket.socket(socket.AF_PACKET,socket.SOCK_RAW); s.bind(('eth0',0))\n"
          "s.send(bytes.fromhex('333300000001"
          f"{macs['red'].replace(':', ''')}"
          "86dd')+ip+icmp)"
      )
      machine.succeed(f"ip netns exec red python3 -c \"{forged}\"")
      machine.succeed("sleep 1")
      machine.succeed(f"ip -6 neigh show to {target} dev virbr0 | grep -qi {macs['blue']}")

  with subtest("a red guest cannot poison IPv6 neighbors with a solicitation"):
      blue_ip6 = "2001:db8::3"
      host_ip6 = "2001:db8::1"
      machine.succeed(
          f"ip -n blue -6 addr add {blue_ip6}/64 dev eth0 nodad",
          f"ip -6 addr add {host_ip6}/64 dev virbr0 nodad",
          f"ip -6 neigh flush to {blue_ip6} dev virbr0",
      )
      forged = (
          "import socket,struct\n"
          f"src=socket.inet_pton(socket.AF_INET6,'{blue_ip6}')\n"
          f"target=socket.inet_pton(socket.AF_INET6,'{host_ip6}')\n"
          "dst=socket.inet_pton(socket.AF_INET6,'ff02::1:ff00:1')\n"
          "payload=struct.pack('!BBHI',135,0,0,0)+target+b'\\x01\\x01'+bytes.fromhex('"
          f"{macs['red'].replace(':', ''')}"
          "')\n"
          "pseudo=src+dst+struct.pack('!I3xB',len(payload),58)\n"
          "data=pseudo+payload\n"
          "if len(data)%2: data+=b'\\x00'\n"
          "words=struct.unpack('!%dH'%(len(data)//2),data)\n"
          "total=sum(words)\n"
          "while total>>16: total=(total&0xffff)+(total>>16)\n"
          "checksum=(~total)&0xffff\n"
          "icmp=payload[:2]+struct.pack('!H',checksum)+payload[4:]\n"
          "ip=struct.pack('!IHBB',6<<28,len(icmp),58,255)+src+dst\n"
          "s=socket.socket(socket.AF_PACKET,socket.SOCK_RAW); s.bind(('eth0',0))\n"
          "s.send(bytes.fromhex('3333ff000001"
          f"{macs['red'].replace(':', ''')}"
          "86dd')+ip+icmp)"
      )
      machine.succeed(f"ip netns exec red python3 -c \"{forged}\"")
      machine.succeed("sleep 1")
      machine.fail(f"ip -6 neigh show to {blue_ip6} dev virbr0 | grep -q .")
''
