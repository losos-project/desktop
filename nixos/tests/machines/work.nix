# The part of the machines test (../machines.nix) about a machine made from the
# template: it boots, is online, and its apps' windows reach the host.
''
  with subtest("losos-machine makes a machine from the shipped template"):
      machine.succeed(
          "losos-machine create work"
          " --image /run/current-system/sw/share/losos/machines/losos-guest.qcow2"
          " --label blue --memory 1536 --cpus 2 --disk 8"
      )
      metadata = machine.succeed(f"cat {definitions}/work/machine.xml")
      assert re.search(r"<\w*:?label>blue</", metadata), metadata
      # The template as a disk of its own, which every machine made from
      # it shares, and the machine's disk over it.
      machine.succeed(f"ls {images} | grep -q '^pm-template-losos-guest-'")
      machine.succeed(f"test -s {images}/pm-machine-work.qcow2")
      machine.succeed("runuser -u nobody -- losos-machine list | grep '^work .*shut off'")  # no password

  with subtest("the machine boots, grows its disk and takes an address"):
      machine.succeed("losos-machine start work")
      assert qemu_is_unprivileged(machine) == 1
      wait_for_agent("work")
      size = int(in_guest("/run/current-system/sw/bin/df", "--output=size", "-B1G", "/").split()[-1])
      assert size >= 7, f"the root is {size} GiB, so it did not grow into the 8 GiB disk"
      address_of("work")

  with subtest("the machine pings the host and past it, and is online"):
      # As the machine's user, from the login shell its apps get, the way
      # someone types it into the machine's Terminal.
      as_user = [
          "/run/current-system/sw/bin/systemd-run", "--quiet", "--user",
          "--machine=user@.host", "--wait", "--pipe", "--",
          "/run/current-system/sw/bin/bash", "-lc",
      ]
      in_guest(*as_user, "ping -c1 -W10 10.139.122.1")
      in_guest(*as_user, "ping -c1 -W10 nmcheck.gnome.org")
      # NetworkManager's connectivity check, which apps in the machine ask
      # before they go online.
      for _ in range(60):
          if in_guest("/run/current-system/sw/bin/nmcli", "-t", "-f", "CONNECTIVITY", "general").strip() == "full":
              break
          time.sleep(5)
      else:
          raise Exception("NetworkManager never found the machine online")

  with subtest("the machine looks .local names up through the host"):
      lanbox.wait_for_unit("avahi-daemon.service")
      address = lanbox.succeed("ip -4 -o addr show eth1 | awk '{print $4}' | cut -d/ -f1").strip()
      machine.wait_until_succeeds(f"resolvectl query lanbox.local | grep -q {address}", timeout=120)
      status = in_guest("/run/current-system/sw/bin/resolvectl", "status")
      print(status)
      assert "-mDNS" in status and "+mDNS" not in status, "the machine multicasts itself"
      for _ in range(30):
          try:
              found = in_guest("/run/current-system/sw/bin/getent", "hosts", "lanbox.local")
              break
          except Exception:
              time.sleep(2)
      else:
          raise Exception("the machine cannot look up lanbox.local")
      assert found.split()[0] == address, f"lanbox.local is {found}, not {address}"
      # The address the host gave is one the machine reaches through NAT.
      in_guest("/run/current-system/sw/bin/ping", "-c", "1", "-W", "5", "lanbox.local")

  with subtest("its user has the folders apps expect"):
      # home-folders.nix, made by the user's tmpfiles when its manager
      # started, which lingering does at boot.
      for folder in [".config/derisk", ".local/share/fonts", ".icons", ".local/state", "Documents"]:
          in_guest("/run/current-system/sw/bin/test", "-d", f"/home/user/{folder}")
      dirs = in_guest("/run/current-system/sw/bin/cat", "/home/user/.config/user-dirs.dirs")
      assert 'XDG_PICTURES_DIR="$HOME/Pictures"' in dirs, dirs

  with subtest("its agent lists the apps it can open"):
      apps = {}
      for line in in_guest(guest_run, "--list").splitlines():
          app, _, name = line.partition("\t")
          apps[app] = name
      # The browser is not one of them: it has a machine of its own.
      for app in ["org.derisk.terminal", "org.derisk.calculator"]:
          assert app in apps, f"{app} is not in {sorted(apps)}"

  with subtest("an app's window reaches the host from the machine's own address"):
      xml = machine.succeed("cat /run/losos-machines/work.xml")
      found = re.search(r"<cid [^>]*address=.(\d+).", xml)
      assert found, f"the running machine has no vsock address: {xml}"
      cid = found.group(1)
      machine.succeed("systemd-run --unit=vsock-listen python3 /etc/vsock-listen.py /tmp/peer")
      # A program in the machine may have reached it before anyone looks.
      machine.wait_until_succeeds("ss -l --vsock | grep -q 7350 || test -s /tmp/peer")
      # As derisk opens it, with the theme it publishes.
      theme = '{"id":"derisk-light","density":"compact"}'
      opening = f"LOSOS_THEME={shlex.quote(theme)} exec {guest_run} org.derisk.terminal"
      in_guest("/bin/sh", "-c", opening)
      machine.wait_until_succeeds("test -s /tmp/peer", timeout=120)
      peer = machine.succeed("cat /tmp/peer").strip()
      assert peer == cid, f"the connection came from {peer}, the machine is {cid}"
      told = in_guest("/bin/sh", "-c", "exec cat /run/user/*/derisk/theme.json").strip()
      assert told == theme, f"the machine's theme is {told}"
''
