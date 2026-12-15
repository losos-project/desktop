# Try boots the desktop kernel and initrd that ship with this image, so the
# machine runs on its own hardware exactly as an installed system would. The
# desktop initrd snapshots the raw disk in /iso/try.squashfs onto tmpfs
# (modules/try.nix), so nothing on the machine's disks is written.
#
# On UEFI this reboots into the medium's own "/Try LosOS Desktop" Limine entry
# through the boot loader's one-shot mechanism rather than jumping kernels in
# place. Raw kexec does not reset the GPU or rerun its firmware, so a kexec from
# the installer onto a desktop kernel leaves an NVIDIA GTX 1660 Super with no
# working framebuffer: the installer's driver already owns the display and,
# most likely, nouveau cannot bring the card back up from that state. A real firmware boot
# does. kexec remains the fallback for BIOS and for a boot that already came
# from the Try entry, where a reboot would loop; that fallback goes through
# systemctl kexec so the installer's services, compositor included, let go of
# the GPU before the jump.
{
  pkgs,
  tryLinux,
  tryInitrd,
  tryCmdline,
}:

pkgs.writeShellApplication {
  name = "losos-installer-try-live";
  runtimeInputs = with pkgs; [
    coreutils
    gnugrep
    gnused
    efibootmgr
    kexec-tools
    systemd
  ];
  text = ''
    set -euo pipefail

    for path in /iso/try.squashfs ${tryLinux} ${tryInitrd} ${tryCmdline}; do
      if [ ! -f "$path" ]; then
        echo "Try LosOS is not on this medium ($path is missing)." >&2
        exit 1
      fi
    done

    # This id must match the entry name in nixos/installer/iso.nix: Limine
    # publishes "/Try LosOS Desktop" with every character outside
    # [A-Za-z0-9+_.@-] replaced by '-', giving this id.
    entry=Try-LosOS-Desktop

    kexec_fallback() {
      cmdline=$(< ${tryCmdline})
      echo "Try LosOS Desktop: kexec into the desktop on this medium" >&2
      kexec -l ${tryLinux} --initrd=${tryInitrd} --command-line="$cmdline"
      systemctl kexec
    }

    # A boot-menu Try already runs with losos.try on its kernel command line,
    # so rebooting back into that entry would loop forever; kexec instead.
    if grep -qwF losos.try /proc/cmdline; then
      kexec_fallback
      exit 0
    fi

    # On UEFI, ask the firmware to start this same stick once more before the
    # internal disk, then set Limine's one-shot entry. systemd rejects the
    # request when the loader has not published that entry or cannot do
    # one-shot boots, which is the signal to fall back.
    if [ -d /sys/firmware/efi ]; then
      current=$(efibootmgr 2>/dev/null | sed -n 's/^BootCurrent: //p' || true)
      if [ -n "$current" ]; then
        efibootmgr --quiet --bootnext "$current" || true
      fi
      if systemctl reboot --boot-loader-entry="$entry"; then
        echo "Try LosOS Desktop: rebooting into the Try entry" >&2
        exit 0
      fi
      echo "Try LosOS Desktop: the firmware did not take the Try entry, so kexec instead" >&2
    fi

    kexec_fallback
  '';
}
