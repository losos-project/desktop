# The part of the service machines test (../service-machines.nix) about the files
# machine: drives in and out of it, and its powering off with none.
''
  import json

  # Has the files machine's QEMU do it, as src/losos-vm has it plug things in,
  # once it listens: its unit is up a moment before that.
  def monitor(*commands):
      said = "\n".join(json.dumps({"execute": c, "arguments": a}) for c, a in (("qmp_capabilities", {}), *commands))
      out = host.succeed(f"(echo '{said}'; sleep 2) | socat -t 5 - UNIX-CONNECT:/run/losos-vm/sys-files/monitor.sock,retry=100,interval=0.1")
      assert '"error"' not in out, out

  def plug(n):
      node = {"node-name": f"stick{n}", "driver": "raw", "file": {"driver": "file", "filename": f"/var/lib/sticks/stick{n}.img"}}
      monitor(
          ("blockdev-add", node),
          ("device_add", {"driver": "usb-storage", "bus": "usb.0", "id": f"usb{n}", "drive": f"stick{n}"}),
      )

  def unplug(n):
      monitor(("device_del", {"id": f"usb{n}"}))
      monitor(("blockdev-del", {"node-name": f"stick{n}"}))

  with step("drives in the files machine, mounted for the person at the screen"):
      host.wait_for_unit("getty@tty1.service")
      host.wait_until_succeeds("loginctl show-seat seat0 -p ActiveSession --value | grep -q .")
      sticks = "/var/lib/sticks"
      for n in (1, 2):
          host.succeed(f"truncate -s 64M {sticks}/stick{n}.img && mkfs.vfat -n STICK{n} {sticks}/stick{n}.img && chown losos-vm-sys-files {sticks}/stick{n}.img")
      host.succeed("systemctl start losos-service-machine-sys-files.service")
      for cycle in range(3):
          for n in (1, 2):
              plug(n)
          for n in (1, 2):
              host.wait_until_succeeds(f"mountpoint -q /run/media/alice/STICK{n}", timeout=600)
          host.succeed("test \"$(stat -c '%U %a' /run/media/alice)\" = 'root 750'", "findmnt -no OPTIONS /run/media/alice/STICK1 | grep -qw noexec")
          host.fail("su alice -c 'mkdir /run/media/alice/mine'")  # the folder is root's
          # Copied in by the person, several at once, and read back.
          host.succeed(
              "for n in 1 2; do su alice -c \"head -c 8M /dev/urandom > /run/media/alice/STICK$n/f$((RANDOM))\" & done; wait"
          )
          host.succeed("su alice -c 'cd /run/media/alice && sha256sum STICK1/* STICK2/* > /tmp/sums-alice'")
          host.succeed("su alice -c 'cd /run/media/alice && sha256sum -c /tmp/sums-alice'")
          for n in (1, 2):
              host.succeed(f"su alice -c 'losos-files eject STICK{n}'")
              host.wait_until_fails(f"mountpoint -q /run/media/alice/STICK{n}", timeout=60)
              unplug(n)
          # On the drives themselves, as written.
          for n in (1, 2):
              host.succeed(f"rm -rf /tmp/check{n} && mkdir /tmp/check{n} && mcopy -s -n -i {sticks}/stick{n}.img '::*' /tmp/check{n}/")
          host.succeed("sed -e 's|STICK1/|/tmp/check1/|' -e 's|STICK2/|/tmp/check2/|' /tmp/sums-alice | sha256sum -c")

  with step("a drive is closed when the files machine is stopped"):
      plug(1)
      host.wait_until_succeeds("mountpoint -q /run/media/alice/STICK1", timeout=600)
      host.succeed("su alice -c 'echo kept > /run/media/alice/STICK1/kept'")
      host.succeed("systemctl stop losos-service-machine-sys-files.service")
      # It turned itself off, and the drive isn't marked as still in use.
      host.fail("journalctl -b -u losos-service-machine-sys-files.service --grep='has not shut down'")
      host.fail(f"fsck.vfat -n {sticks}/stick1.img | grep -i 'not properly unmounted'")
      host.succeed(f"mtype -i {sticks}/stick1.img ::kept | grep -qx kept")
      host.succeed("systemctl start losos-service-machine-sys-files.service")

  with step("the files machine powers off once nothing is plugged in"):
      host.wait_until_fails("systemctl is-active losos-service-machine-sys-files.service", timeout=300)
      # By itself, not for a fault.
      host.succeed("systemctl show -P Result losos-service-machine-sys-files.service | grep -qx success")
      host.fail("test -e /run/losos-machines/sys-files.xml")
''
