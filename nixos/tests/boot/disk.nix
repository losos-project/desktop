# The part of the boot test (../boot.nix) about the disk the image booted from:
# what first boot laid out, swap, the ESP and /usr; and the emergency shell.
''
  with subtest("first boot laid out the disk with systemd-repart"):
      machine.succeed("findmnt --kernel --types ext4 /")
      machine.succeed("findmnt --kernel /home")
      # slot B exists and is waiting for sysupdate
      machine.succeed("sfdisk --json /dev/vda | grep -c '\"name\": \"_empty\"' | grep -qx 2")
      machine.succeed("swapon --show=NAME --noheadings | grep -q dm-")

  with subtest("swap comes from the disk that booted, beside a second LosOS disk"):
      # vdb stands in for another LosOS disk in the same PC: a partition
      # labelled losos-swap, as first boot would have made there.
      # by-partlabel would now name either disk; swap.nix's link names
      # only the one root was mounted from.
      # Its /usr is of the same version, so the UUIDs are the same too.
      usr = machine.succeed(
          "lsblk --raw --noheadings --output PARTUUID,PARTTYPE,PARTLABEL /dev/vda"
          " | awk '$3 == \"losos-desktop_1\" { print \"size=8M, uuid=\" $1 \", type=\" $2 \", name=\" $3 }'"
      )
      assert usr.count("uuid=") == 2, usr
      swap = "size=32M, type=0657FD6D-A4AB-43C4-84E5-0933C84B4F4F, name=losos-swap"
      machine.succeed(f"printf 'label: gpt\\n{swap}\\n{usr}' | sfdisk --quiet /dev/vdb")
      machine.succeed("udevadm settle")
      machine.succeed("test -e /dev/vdb1")
      machine.succeed('test "$(lsblk --noheadings --nodeps --output PKNAME "$(readlink -f /dev/disk/by-loader/swap)")" = vda')
      # udisks is told the same, and leaves the other disk alone.
      for disk in ["vda", "vda1"]:
          machine.succeed(f"udevadm info --query=property --name=/dev/{disk} | grep -qx UDISKS_SYSTEM=1")
      machine.fail("udevadm info --query=property --name=/dev/vdb | grep -q UDISKS_SYSTEM")
      # The boot that matters is the next one, with both disks there from
      # the start; the last subtest checks it.

  with subtest("an emergency shell starts with no splash to end"):
      machine.succeed("systemctl cat emergency.service | grep -q '^ExecStartPre=-.*plymouth quit'")

  with subtest("Limine chainloaded the UKI and named the disk it came from"):
      # Limine's LoaderInfo, and the LoaderDevicePartUUID gpt-auto found
      # root and the ESP by (limine.nix).
      loader = machine.succeed(
          "tail -c +5 /sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f | tr -d '\\0'"
      )
      assert loader.startswith("Limine"), loader
      machine.succeed("grep -q 'usrhash=' /proc/cmdline")
      esp = machine.succeed("bootctl --print-esp-path").strip()
      machine.succeed(f"test -f {esp}/EFI/Linux/losos-desktop_1.efi")
      machine.succeed(f"test -f {esp}/limine.conf")
      machine.fail(f"test -e {esp}/EFI/losos/grubenv")
      # UEFI reads the config beside the EFI program. It must name the
      # UKI, not a shifted empty field, and must not turn the menu to
      # text by asking for serial.
      machine.succeed(
          f"grep -q 'path: boot():/EFI/Linux/losos-desktop_1.efi' {esp}/EFI/BOOT/limine.conf"
      )
      machine.succeed(f"grep -qx '/LosOS Desktop 1' {esp}/EFI/BOOT/limine.conf")
      machine.fail(f"grep -qx 'serial: yes' {esp}/EFI/BOOT/limine.conf")
      # The bless runs after boot-complete.target, which comes after
      # multi-user.target, so it can still be queued here; waiting
      # still fails if its job was dropped or it failed.
      machine.wait_for_unit("losos-limine-bless.service")

  with subtest("/usr is dm-verity and the store lives on it"):
      assert "ACTIVE" in machine.succeed("dmsetup info --target verity usr")
      machine.succeed("df --output=source /nix/store | tail -n1 | grep -qx /dev/mapper/usr")
''
