# limine.conf for the installer medium (../iso.nix), as a function of the
# firmware that reads it: "efi" or "bios".
{
  config,
  lib,
  pkgs,
  salmon,
}:

let
  # The command line of a BIOS start; UEFI starts the UKI, which has it inside.
  cmdline = config.boot.uki.settings.UKI.Cmdline;
in
# UEFI must not ask for serial: Limine then skips its graphical terminal on
# every machine with a serial port, QEMU's OVMF too. BIOS does want it. Under
# Secure Boot, Limine shows no picture without its hash after a `#`.
firmware:
let
  name = if firmware == "efi" then "limine.conf" else "limine-bios.conf";
  wallpaper = if firmware == "efi" then "boot():/limine/salmon.png" else "boot():/boot/salmon.png";
  pictureHash = lib.optionalString (firmware == "efi") "#$(b2sum < ${salmon} | cut -c-128)";
  serial = if firmware == "efi" then "" else "serial: yes\nserial_baudrate: 115200\n";
  installEntry =
    if firmware == "efi" then
      ''
        protocol: efi
        path: boot():/EFI/Linux/installer.efi
      ''
    else
      ''
        protocol: linux
        path: boot():/boot/linux
        module_path: boot():/boot/initrd
        cmdline: ${cmdline}
      '';
  header = ''
    timeout: 3
    ${serial}wallpaper: ${wallpaper}${pictureHash}
    wallpaper_style: centered
    backdrop: 0a0e12
    term_background: 800a0e12
    term_foreground: e2e8ee
    term_background_bright: 48b3c0
    term_foreground_bright: 0a0e12
    interface_branding: ${config.system.nixos.distroName}
    interface_branding_colour: 48b3c0
    interface_help_colour: 94a2b0

  '';
in
assert (firmware == "efi" || firmware == "bios");
assert (firmware == "efi" -> !lib.hasInfix "serial:" header);
assert (
  firmware == "bios"
  -> lib.hasInfix "serial: yes" header && lib.hasInfix "serial_baudrate: 115200" header
);
assert (firmware == "efi" -> lib.hasInfix "protocol: efi" installEntry);
assert (firmware == "bios" -> lib.hasInfix "protocol: linux" installEntry);
assert (firmware == "efi" -> lib.hasInfix "boot():/limine/salmon.png" header);
assert (firmware == "bios" -> lib.hasInfix "boot():/boot/salmon.png" header);
pkgs.runCommand name { } ''
  cat > $out <<EOF
  ${header}/Install LosOS Desktop
      comment: Install LosOS Desktop
  ${installEntry}
  EOF
  # Limine throws away an entry without a protocol and path, and with none
  # left it only shows "config file contains no valid entries".
  awk '
    function finish() {
      if (!has_protocol || !has_path)
        fail("entry \"" entry "\" has no protocol or path")
    }
    function fail(msg) {
      print "installer limine.conf: " msg > "/dev/stderr"
      bad = 1
    }
    /^\/[^\/]/ {
      if (entry != "")
        finish()
      entry = $0
      entries++
      has_protocol = 0
      has_path = 0
      seen[$0] = 1
      next
    }
    entry != "" && /^[[:space:]]*protocol:/ { has_protocol = 1 }
    entry != "" && /^[[:space:]]*path:/ { has_path = 1 }
    END {
      if (entry != "")
        finish()
      if (entries == 0)
        fail("no boot entries")
      if (!("/Install LosOS Desktop" in seen))
        fail("missing entry \"/Install LosOS Desktop\"")
      if (bad)
        exit 1
    }
  ' "$out"
''
