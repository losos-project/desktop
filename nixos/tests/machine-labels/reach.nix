# Who reaches whom in the machine-labels test (../machine-labels.nix), for a
# machine of each label.
{ internetAddress, lan }:

''
  with subtest("a red machine gets DHCP, DNS and the internet, and nothing else"):
      hook("red", "started", definition("red", port="lab-red"))
      red_ip = stand_in("red", "lab-red", macs["red"])
      for tcp in ["", "+tcp"]:
          answer = machine.succeed(f"ip netns exec red dig {tcp} +short +tries=1 +time=3 @10.139.122.1 known.test")
          assert answer.strip() == "10.139.122.50", answer
      reaches("red", "${internetAddress}")
      not_reaches("red", "${lan}")
      not_reaches("red", "10.139.122.1")
      machine.fail("ip netns exec red curl -sf --max-time 3 http://10.139.122.1:8000/")
      internet.succeed(
          "python3 -c 'import socket; s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); "
          "s.bind((\"${lan}\",67)); s.settimeout(3); open(\"/tmp/udp67.ready\",\"w\").close(); "
          "s.recvfrom(1024); open(\"/tmp/udp67.received\",\"w\").close()' >/dev/null 2>&1 &"
      )
      internet.wait_until_succeeds("test -e /tmp/udp67.ready")
      machine.succeed(
          "ip netns exec red python3 -c 'import socket; "
          "socket.socket(socket.AF_INET,socket.SOCK_DGRAM).sendto(b\"probe\",(\"${lan}\",67))'"
      )
      internet.succeed("sleep 1")
      internet.fail("test -e /tmp/udp67.received")

  with subtest("a blue machine reaches the host, the LAN and the internet"):
      hook("blue", "started", definition("blue", port="lab-blue"))
      blue_ip = stand_in("blue", "lab-blue", macs["blue"])
      reaches("blue", "10.139.122.1")
      reaches("blue", "${lan}")
      reaches("blue", "${internetAddress}")
      machine.succeed("ip netns exec blue curl -sf --max-time 3 http://10.139.122.1:8000/")

  hook("blue2", "started", definition("blue", port="lab-blue2", mac=macs["blue2"]))
  blue2_ip = stand_in("blue2", "lab-blue2", macs["blue2"])
  hook("green", "started", definition("green", port="lab-green"))
  green_ip = stand_in("green", "lab-green", macs["green"])
  hook(
      "boxes",
      "started",
      definition("green", template="losos-boxes", port="lab-boxes", mac=macs["boxes"]),
  )
  boxes_ip = stand_in("boxes", "lab-boxes", macs["boxes"])
  hook("unknown", "prepare", definition(port="lab-unknown", mac=macs["unknown"]))
  unknown_ip = stand_in("unknown", "lab-unknown", macs["unknown"])

  with subtest("machines reach their own label's and the boxes machine, and no other"):
      reaches("blue", blue2_ip)
      reaches("blue2", blue_ip)
      not_reaches("blue", green_ip)
      not_reaches("green", blue_ip)
      reaches("blue", boxes_ip)
      reaches("green", boxes_ip)
      reaches("boxes", blue_ip)

  with subtest("red reaches no machine, and no machine reaches red"):
      not_reaches("red", blue_ip)
      not_reaches("red", boxes_ip)
      not_reaches("blue", red_ip)
      not_reaches("boxes", red_ip)
''
