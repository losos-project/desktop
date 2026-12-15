# Boot the desktop's own kernel and initrd the way the ISO's Try entry does,
# with a synthetic Try medium that shows up late, and check losos-try-attach
# gets as far as the snapshot's ESP. Booting the whole image would take a
# machine of the size the ISO builds; the unit only needs the initrd, a medium
# with try.squashfs on it, and a raw disk with a GPT inside.
#
# The medium is a USB CD-ROM plugged in once the unit says it is waiting.
# Without the wait, mount ran before the drive existed, failed with "Can't
# lookup blockdev", and the boot hung on the by-partuuid start job; without
# losetup and dmsetup in the initrd it failed one step later.
{ self, pkgs }:

let
  desktop = self.nixosConfigurations.losos-desktop-x86_64.config;
  label = "losos-test-x86_64";
  esp = "ed9735fe-28f6-4169-fbb8-0af499bc3086";
  # Up to this many two-second polls for each line of the unit's progress.
  polls = "300";
in
pkgs.runCommand "try-attach"
  {
    nativeBuildInputs = with pkgs; [
      coreutils
      gnugrep
      qemu
      squashfsTools
      util-linux
      xorriso
    ];
  }
  ''
    set -eu

    truncate -s 256M disk.raw
    sfdisk disk.raw <<'TABLE'
    label: gpt
    size=64M, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, uuid=${esp}, name="esp"
    size=64M, type=8484680c-9521-48c6-9c11-b0720656f69e, name="usr-a"
    TABLE
    mkdir image iso
    cp --sparse=always disk.raw image/
    mksquashfs image iso/try.squashfs -noappend -all-root -no-hardlinks \
      -comp zstd -no-progress > /dev/null
    xorriso -as mkisofs -iso-level 3 -rational-rock -volid ${label} \
      -o try.iso iso 2> /dev/null

    # The kernel's command line as the Try entry gives it, less the verity
    # hash of a /usr this disk does not have.
    mkfifo monitor.in monitor.out
    qemu-system-x86_64 -machine pc,accel=kvm:tcg -cpu max -m 2048 \
      -display none -no-reboot -serial file:serial.log -monitor pipe:monitor \
      -kernel ${desktop.boot.uki.settings.UKI.Linux} \
      -initrd ${desktop.boot.uki.settings.UKI.Initrd} \
      -append "console=ttyS0 module.sig_enforce=1 root=/dev/disk/by-loader/root losos.esp=${esp} losos.try=1 losos.iso=${label} systemd.journald.forward_to_console=1 systemd.journald.max_level_console=debug" \
      -device qemu-xhci,id=xhci \
      -drive if=none,id=medium,media=cdrom,readonly=on,file=try.iso &
    vm=$!
    trap 'kill $vm 2> /dev/null || true' EXIT

    # Poll the console for a line of the unit's progress, or its failure.
    await() {
      for _ in $(seq ${polls}); do
        if grep -q "losos-try-attach: $1" serial.log 2> /dev/null; then return 0; fi
        if grep -q -e 'losos-try-attach: .*did not appear' \
          -e 'losos-try-attach.*command not found' serial.log 2> /dev/null; then break; fi
        sleep 2
      done
      echo "no \"$1\" from losos-try-attach; the console:" >&2
      cat serial.log >&2
      exit 1
    }

    await "waiting for the medium ${label}"
    sleep 5
    echo 'device_add usb-storage,bus=xhci.0,drive=medium' > monitor.in
    await "found the medium"
    await "snapshot of .* attached"
    await "the Try disk's ESP ${esp} is there"
    touch $out
  ''
