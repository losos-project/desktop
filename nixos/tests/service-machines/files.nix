# The part of the service machines test (../service-machines.nix) about the files
# machine: drives in and out of it, and its powering off with none.
''
  with step("drives in the files machine, mounted for the person at the screen"):
      host.wait_for_unit("getty@tty1.service")
      host.wait_until_succeeds("loginctl show-seat seat0 -p ActiveSession --value | grep -q .")
      for n in (1, 2):
          host.succeed(f"truncate -s 64M /tmp/stick{n}.img && mkfs.vfat -n STICK{n} /tmp/stick{n}.img")
      host.succeed("systemctl start losos-service-machine-sys-files.service")
      for cycle in range(3):
          for n in (1, 2):
              host.succeed(f"{virsh} attach-disk sys-files /tmp/stick{n}.img sd{chr(ord('a') + n)} --targetbus usb --live")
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
              host.succeed(f"{virsh} detach-disk sys-files sd{chr(ord('a') + n)} --live")
          # On the drives themselves, as written.
          for n in (1, 2):
              host.succeed(f"rm -rf /tmp/check{n} && mkdir /tmp/check{n} && mcopy -s -n -i /tmp/stick{n}.img '::*' /tmp/check{n}/")
          host.succeed("sed -e 's|STICK1/|/tmp/check1/|' -e 's|STICK2/|/tmp/check2/|' /tmp/sums-alice | sha256sum -c")

  with step("the files machine powers off once nothing is plugged in"):
      host.wait_until_fails("systemctl is-active losos-service-machine-sys-files.service", timeout=300)
      host.succeed(f"{virsh} domstate sys-files | grep -q 'shut off'")
''
