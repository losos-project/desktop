# losos-boot-order, which puts LosOS first in the firmware's boot order.
# Called by limine.nix; losos-boot-order.service (limine-units.nix) runs it.
#
# The firmware entry the Windows installer adds for Limine goes first in
# the boot order, and Windows' own updates and some firmware put Windows
# Boot Manager back in front of it (docs/windows-installer.md). Limine's
# menu offers Windows anyway, so each LosOS boot that gets as far as
# boot-complete.target puts LosOS's entry first again, whether it names
# Limine (under shim's second-stage file name) or the shim beside it
# (shim.nix). A disk the image or the installer laid out starts from the
# removable-media path and has no entry, and this does nothing there.
{ pkgs }:

pkgs.writeShellApplication {
  name = "losos-boot-order";
  runtimeInputs = [
    pkgs.coreutils
    pkgs.efibootmgr
    pkgs.gnugrep
    pkgs.gnused
  ];
  text = ''
    [ -d /sys/firmware/efi ] || exit 0
    entries=$(efibootmgr --verbose)
    ours=$(printf '%s\n' "$entries" \
      | grep -iF -e '\EFI\losos\grub' -e '\EFI\losos\shim' \
      | sed -n 's/^Boot\([0-9A-Fa-f]\{4\}\).*/\1/p' \
      | head -n 1 || true)
    [ -n "$ours" ] || exit 0
    order=$(printf '%s\n' "$entries" | sed -n 's/^BootOrder: //p')
    [ "''${order%%,*}" = "$ours" ] && exit 0
    rest=$(printf '%s\n' "$order" | tr , '\n' | grep -vixF "$ours" | paste -sd, || true)
    efibootmgr --quiet --bootorder "$ours''${rest:+,$rest}"
    echo "Put Boot$ours, LosOS, first in the boot order again."
  '';
}
