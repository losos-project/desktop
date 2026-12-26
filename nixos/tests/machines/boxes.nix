# The part of the machines test (../machines.nix) about the LosOS boxes machine:
# it finds the box, stays paired, opens its keyring and routes the others.
''
  with subtest("a LosOS boxes machine finds the box through the host and offers it"):
      machine.fail("command -v losos")
      machine.wait_for_unit("losos-boxes-relay.service")
      machine.wait_for_unit("losos-boxes-dns.service")
      machine.succeed(f"{virsh} net-dumpxml default | grep -q hostsdir=/run/losos-boxes/hosts")
      machine.succeed("test -L /run/losos-boxes/network.xml", "test ! -e /etc/followed")
      # Made at boot, as the system makes its machines, and not started.
      machine.wait_for_unit("losos-system-machines.service")
      assert machine.succeed(f"{virsh} domstate boxes").strip() == "shut off"
      # Started by the first box that answers, which lanbox does.
      machine.succeed("systemctl start losos-boxes-wake.service")
      machine.wait_until_succeeds(f"{virsh} domstate boxes | grep -qx running", timeout=120)
      machine.wait_until_succeeds(
          "systemctl show -P ActiveState losos-boxes-wake.service | grep -qx inactive", timeout=60
      )
      machine.succeed("journalctl -u losos-boxes-wake --no-pager | grep -q 'a box is here'")
      machine.wait_until_succeeds(
          f"{virsh} qemu-agent-command boxes '{{\"execute\":\"guest-ping\"}}'", timeout=900
      )
      machine.wait_until_succeeds(f"{virsh} domifaddr boxes | grep -q 10.139.122.", timeout=300)
      found = re.search(r"(10\.139\.122\.\d+)", machine.succeed(f"{virsh} domifaddr boxes"))
      assert found, "the LosOS boxes machine has no address"
      boxes_address = found.group(1)
      for _ in range(90):
          apps = in_guest(guest_run, "--list", domain="boxes")
          if "losos-box-lanbox.local\tlanbox" in apps:
              break
          time.sleep(2)
      else:
          print(machine.succeed("journalctl -u losos-boxes-relay --no-pager"))
          raise Exception(f"the LosOS boxes machine offers no lanbox: {apps}")
      print(apps)
      entry = in_guest(
          "/run/current-system/sw/bin/cat",
          "/home/user/.local/share/applications/losos-box-lanbox.local.desktop",
          domain="boxes",
      )
      print(entry)
      assert "\nExec=derisk-terminal --app-id=org.losos.Boxes --title=lanbox losos-boxes terminal http://lanbox.local\n" in entry
      assert "\nComment=LosOS v0.4.0 box at lanbox.local\n" in entry
      # The machine's own resolved does no mDNS: what it found came
      # through the host's.
      status = in_guest("/run/current-system/sw/bin/resolvectl", "status", domain="boxes")
      assert "+mDNS" not in status, status

  with subtest("a paired machine starts without LAN discovery, until logout"):
      uuid = machine.succeed(f"{virsh} domuuid boxes").strip()
      paired = f"/var/lib/losos-boxes/paired/{uuid}"
      # Nothing is remembered yet: the machine's `losos` knows no box.
      machine.fail(f"test -e {paired}")
      # The machine reports a box reachable through its edge, which the
      # host's relay writes down. The watcher's poll reports this; here the
      # subcommand stands in for one, so no box behind an edge is needed.
      in_guest("/run/current-system/sw/bin/losos-boxes", "paired", "yes", domain="boxes")
      machine.wait_for_file(paired, timeout=60)
      machine.succeed(f"stat -c %a {paired} | grep -qx 600")
      # Stopped with the box's announcer off, it still starts: the pairing
      # the relay kept, not the network, says to.
      machine.succeed(f"{virsh} shutdown boxes")
      machine.wait_until_succeeds(f"{virsh} domstate boxes | grep -qx 'shut off'", timeout=120)
      lanbox.succeed("systemctl stop avahi-daemon.service")
      machine.succeed("systemctl start losos-boxes-wake.service")
      machine.wait_until_succeeds(f"{virsh} domstate boxes | grep -qx running", timeout=120)
      machine.wait_until_succeeds(
          f"{virsh} qemu-agent-command boxes '{{\"execute\":\"guest-ping\"}}'", timeout=900
      )
      machine.succeed(
          "journalctl -u losos-boxes-wake --no-pager | grep -q 'remembered away boxes'"
      )
      # `losos logout`, which forgets the box, has the machine take the
      # pairing back, and the host's note of it goes.
      in_guest("/run/current-system/sw/bin/losos-boxes", "paired", "no", domain="boxes")
      machine.wait_until_fails(f"test -e {paired}", timeout=60)
      # With nothing remembered it waits for a box again.
      machine.succeed(f"{virsh} shutdown boxes")
      machine.wait_until_succeeds(f"{virsh} domstate boxes | grep -qx 'shut off'", timeout=120)
      machine.succeed("systemctl start losos-boxes-wake.service")
      machine.sleep(20)
      assert machine.succeed(f"{virsh} domstate boxes").strip() == "shut off"
      machine.succeed("systemctl stop losos-boxes-wake.service")
      # A box on the network still starts it, as before.
      lanbox.succeed("systemctl start avahi-daemon.service")
      machine.succeed("systemctl start losos-boxes-wake.service")
      machine.wait_until_succeeds(f"{virsh} domstate boxes | grep -qx running", timeout=120)
      machine.wait_until_succeeds(
          f"{virsh} qemu-agent-command boxes '{{\"execute\":\"guest-ping\"}}'", timeout=900
      )

  with subtest("the LosOS boxes machine's keyring opens with the password the host keeps"):
      uuid = machine.succeed(f"{virsh} domuuid boxes").strip()
      machine.wait_until_succeeds(f"test -s /var/lib/losos-boxes/keyrings/{uuid}", timeout=300)
      machine.succeed(f"stat -c %U:%a /var/lib/losos-boxes/keyrings/{uuid} | grep -qx losos-boxes:600")
      # The login keyring was made with it, with nobody asked.
      for _ in range(60):
          made = in_guest(
              "/run/current-system/sw/bin/sh", "-c",
              "test -s /home/user/.local/share/keyrings/login.keyring && echo made || true",
              domain="boxes",
          )
          if "made" in made:
              break
          time.sleep(2)
      else:
          raise Exception("the LosOS boxes machine made no login keyring")

  with subtest("the other machines reach the box through the LosOS boxes machine"):
      machine.wait_until_succeeds(
          f"grep -qx '{boxes_address} lanbox.local' /run/losos-boxes/hosts/boxes", timeout=120
      )
      for _ in range(30):
          found = in_guest("/run/current-system/sw/bin/getent", "hosts", "lanbox.local")
          if found.split()[0] == boxes_address:
              break
          time.sleep(2)
      else:
          raise Exception(f"lanbox.local is {found} for the machine, not {boxes_address}")
      request = (
          "exec 3<>/dev/tcp/{host}/80;"
          " printf 'GET / HTTP/1.1\\r\\nHost: {name}\\r\\nConnection: close\\r\\n\\r\\n' >&3;"
          " cat <&3"
      )
      answer = in_guest(
          "/run/current-system/sw/bin/bash", "-c",
          request.format(host="lanbox.local", name="lanbox.local"),
      )
      assert answer.rstrip().endswith("admin pages"), answer
      # The box saw the connection come from the host's LAN address, which
      # is where the LosOS boxes machine's traffic leaves libvirt's NAT.
      lanbox.succeed("grep -q 'GET / ' /var/log/nginx/access.log")
      # A name that is not a box gets nothing passed on.
      refused = in_guest(
          "/run/current-system/sw/bin/bash", "-c",
          request.format(host=boxes_address, name="printer.local") + " || true",
      )
      assert "admin pages" not in refused, refused

  with subtest("a stopped LosOS boxes machine routes nothing"):
      machine.succeed("losos-machine remove boxes")
      machine.wait_until_fails("test -e /run/losos-boxes/hosts/boxes", timeout=60)
''
