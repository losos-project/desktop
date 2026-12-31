# The part of the boot test (../boot.nix) about what the firmware starts: shim
# and Limine on the ESP, the firmware's boot order, and the boots after it.
# `esp` is disk.nix's, and `json` is imported by ../boot.nix's own subtests.
{ nodes }:

''
  with subtest("An update's Limine replaces the one on the ESP"):
      # losos-limine-update runs once the bless has, and records what it
      # installed. A Limine that is not this version's, and the
      # systemd-boot older installs started with, are both replaced,
      # each by shim with Limine beside it. The file beside shim is named
      # grubx64.efi because that is the name shim loads (shim.nix).
      # image.nix gives the node a Secure Boot certificate and signs
      # nothing, so this is /usr's Limine, and the reboot below starts
      # the result. secure-boot.nix has the signed one.
      machine.wait_for_unit("losos-limine-update.service")
      machine.succeed(f"test -f {esp}/EFI/losos/installed")
      limine = "${nodes.machine.system.build.limine.efi}/limine.efi"
      shim = "${nodes.machine.system.build.secureBoot.shimFile}"
      machine.succeed(f"cmp {shim} {esp}/EFI/BOOT/BOOTX64.EFI")
      machine.succeed(f"cmp {limine} {esp}/EFI/BOOT/grubx64.efi")
      machine.succeed(f"test -f {esp}/EFI/BOOT/mmx64.efi")
      machine.succeed(f"test -f {esp}/ENROLL_THIS_KEY_IN_MOKMANAGER.cer")
      machine.succeed(f"printf older >> {esp}/EFI/BOOT/grubx64.efi")
      machine.succeed(f"mkdir -p {esp}/EFI/systemd")
      machine.succeed(
          f"cp ${nodes.machine.systemd.package}/lib/systemd/boot/efi/systemd-bootx64.efi {esp}/EFI/systemd/"
      )
      machine.succeed(f"rm {esp}/EFI/losos/installed")
      machine.succeed("systemctl restart losos-limine-update.service")
      machine.succeed(f"cmp {shim} {esp}/EFI/BOOT/BOOTX64.EFI")
      machine.succeed(f"cmp {limine} {esp}/EFI/BOOT/grubx64.efi")
      machine.succeed(f"cmp {shim} {esp}/EFI/systemd/systemd-bootx64.efi")
      machine.succeed(f"cmp {limine} {esp}/EFI/systemd/grubx64.efi")
      machine.succeed(f"test -f {esp}/EFI/losos/installed")

  with subtest("Settings can ask shim to enroll LosOS's key at the next start"):
      # What derisk's System page reads and starts (secure-boot.nix).
      # Taken back at the end, or MokManager would wait at the
      # reboots below for someone to type the code.
      status = json.loads(machine.succeed("losos-secure-boot"))
      assert status == {"secure_boot": False, "key": "missing", "code": None}, status
      machine.succeed("systemctl start losos-secure-boot-enroll.service")
      status = json.loads(machine.succeed("losos-secure-boot"))
      assert status["key"] == "requested", status
      assert len(status["code"]) == 8 and status["code"].isdigit(), status
      shim_guid = "605dab50-e046-4300-abb6-3dd810dd8b23"
      machine.succeed(f"test -f /sys/firmware/efi/efivars/MokNew-{shim_guid}")
      machine.succeed(f"test -f /sys/firmware/efi/efivars/MokAuth-{shim_guid}")
      machine.succeed("systemctl start losos-secure-boot-cancel.service")
      status = json.loads(machine.succeed("losos-secure-boot"))
      assert status == {"secure_boot": False, "key": "missing", "code": None}, status
      machine.fail(f"test -f /sys/firmware/efi/efivars/MokNew-{shim_guid}")

  with subtest("LosOS's firmware entry goes back to the front of the boot order"):
      # The entry the Windows installer adds, and Windows putting its
      # own back in front of it (limine.nix, losos-boot-order). The loader
      # path is shim's second-stage name; the file there is Limine.
      efibootmgr = "${nodes.machine.system.build.limine.efibootmgr}/bin/efibootmgr"
      machine.wait_for_unit("losos-boot-order.service")
      part = machine.succeed(
          "lsblk --noheadings --output PARTN "
          f"$(findmnt --noheadings --output SOURCE --types vfat --mountpoint {esp})"
      ).strip()
      machine.succeed(
          f"{efibootmgr} --quiet --create --disk /dev/vda --part {part} "
          "--label LosOS --loader '\\EFI\\losos\\grubx64.efi'"
      )
      ours = machine.succeed(
          f"{efibootmgr} | sed -n 's/^Boot\\([0-9A-F]\\{{4\\}}\\)\\* LosOS\\([[:space:]].*\\)\\?$/\\1/p'"
      ).strip()
      order = machine.succeed(f"{efibootmgr} | sed -n 's/^BootOrder: //p'").strip().split(",")
      others = [entry for entry in order if entry != ours]
      assert others, order
      machine.succeed(f"{efibootmgr} --quiet --bootorder {','.join(others + [ours])}")
      machine.succeed("systemctl restart losos-boot-order.service")
      machine.succeed(f"{efibootmgr} | grep -qx 'BootOrder: {ours},.*'")

  with subtest("A counted UKI is blessed once it boots under UEFI Limine"):
      # As boot-bios.nix checks it under a BIOS: the name sysupdate gives
      # a new UKI (update.nix), counted down by renaming the file and
      # settled by losos-limine-bless.
      machine.succeed(
          f"mv {esp}/EFI/Linux/losos-desktop_1.efi '{esp}/EFI/Linux/losos-desktop_1+3-0.efi'"
      )
      machine.shutdown()
      machine.start()
      # The power goes as soon as this start has spent its try, and the menu
      # already names the file as the try left it.
      machine.wait_for_unit("losos-limine-trial.service")
      print(machine.succeed(f"ls {esp}/EFI/Linux/"))
      machine.crash()
      machine.start()
      machine.wait_for_unit("multi-user.target")
      machine.wait_for_unit("losos-limine-bless.service")
      machine.succeed(f"test -f {esp}/EFI/Linux/losos-desktop_1.efi")
      machine.fail(f"ls {esp}/EFI/Linux/ | grep -q '+'")
      machine.fail(f"test -e {esp}/EFI/losos/grubenv")

  with subtest("a boot with a second LosOS disk takes swap and /usr from its own"):
      # vdb's losos-swap partition was there for the whole of the boot
      # above, so by-partlabel could have named it.
      machine.succeed("swapon --show=NAME --noheadings | grep -q dm-")
      machine.succeed("dmsetup deps -o devname swap | grep -q '(vda[0-9]*)'")
      machine.succeed("dmsetup deps -o devname usr | grep -q '(vda[0-9]*) (vda[0-9]*)'")
''
