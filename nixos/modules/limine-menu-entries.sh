# Spent (tries left 0) after everything else. Newest version first in each.
awk -F '|' '
  {
    spent = ($2 == "0")
    print spent "|" $0
  }
' "$work/ukilist" | sort -t '|' -k1,1n -k2,2Vr > "$work/sorted"

wallpaper_hash=
if [ -f "$wallpaper_src" ] && command -v b2sum >/dev/null; then
  wallpaper_hash=$(b2sum "$wallpaper_src" | awk '{print $1}')
fi

{
  count=0
  while IFS='|' read -r spent version left file uuid on_esp; do
    [ -n "$file" ] || continue
    [ -n "$spent" ] || continue
    count=$((count + 1))
    if [ "$left" = 0 ]; then
      title="$name $version (failed to start)"
    else
      title="$name $version"
    fi
    # The visible name is the comment people read. LoaderEntrySelected is
    # derived from it and is not the UKI's file name; trial and bless find
    # the file by this system's version instead.
    if [ "$on_esp" = 1 ]; then
      path="boot():/EFI/Linux/$file"
    else
      path="guid($uuid):/EFI/Linux/$file"
    fi
    printf '/%s\n' "$title"
    printf '    comment: %s\n' "$title"
    printf '    protocol: efi\n'
    printf '    path: %s\n' "$path"
    printf '    if_fw_type: UEFI\n'
    printf '\n'

    # One line, the UKI's command line with root already named for a BIOS
    # boot (uki-files.nix). losos.esp is this disk's ESP, which the file
    # cannot know.
    cmdfile=$work/${id}_$version.cmdline
    if [ "$bios" = 1 ] && [ -f "$cmdfile" ] && [ -f "$work/${id}_$version.linux" ]; then
      cmdline=$(head -n 1 "$cmdfile")
      cmdline="$cmdline losos.esp=$esp_uuid losos.uki=$file"
      if [ "$on_esp" = 1 ]; then
        kpath="boot():/EFI/Linux/${id}_$version.linux"
        ipath="boot():/EFI/Linux/${id}_$version.initrd"
      else
        kpath="guid($uuid):/EFI/Linux/${id}_$version.linux"
        ipath="guid($uuid):/EFI/Linux/${id}_$version.initrd"
      fi
      printf '/%s\n' "$title"
      printf '    comment: %s\n' "$title"
      printf '    protocol: linux\n'
      printf '    path: %s\n' "$kpath"
      printf '    module_path: %s\n' "$ipath"
      printf '    cmdline: %s\n' "$cmdline"
      printf '    if_fw_type: BIOS\n'
      printf '\n'
    fi
  done < "$work/sorted"
  printf '%s\n' "$count" > "$work/count"
} > "$work/entries"

# Windows Boot Manager, when it shares the ESP.
if [ -f "$work/windows" ] || [ -f "$(cat "$work/esp-mount" 2>/dev/null || echo /none)/EFI/Microsoft/Boot/bootmgfw.efi" ]; then
  cat >> "$work/entries" <<'EOF'
/Windows
    comment: Windows
    protocol: efi
    path: boot():/EFI/Microsoft/Boot/bootmgfw.efi
    if_fw_type: UEFI

EOF
fi

# Fail before anything is written when there is nothing to boot, rather than
# leaving a menu with no entries that Limine refuses.
entries=$(cat "$work/count")
if [ -f "$work/windows" ] || [ -f "$(cat "$work/esp-mount" 2>/dev/null || echo /none)/EFI/Microsoft/Boot/bootmgfw.efi" ]; then
  entries=$((entries + 1))
fi
if [ "$entries" -lt 1 ]; then
  echo "losos-limine-menu: no boot entries for $target; leaving its limine.conf as it is" >&2
  echo "losos-limine-menu: expected ${id}_<version>[+<left>[-<done>]].efi under EFI/Linux" >&2
  if [ -s "$work/skipped" ]; then
    while IFS= read -r name; do
      echo "losos-limine-menu: skipped $name" >&2
    done < "$work/skipped"
  fi
  exit 1
fi

# serial: yes makes Limine's UEFI build skip the graphical terminal, so a
# machine with a serial port (QEMU's OVMF among them) would draw text and
# no salmon. UEFI reads the config beside its EFI program and ignores
# /limine.conf. BIOS does not look there; it reads /limine.conf, where
# serial stays on and the graphical menu still starts.
header() {
  local serial=$1 picture='boot():/limine/salmon.png'
  printf 'timeout: 3\n'
  if [ "$serial" = 1 ]; then
    printf 'serial: yes\n'
    printf 'serial_baudrate: 115200\n'
  elif [ -n "$wallpaper_hash" ]; then
    # Under Secure Boot Limine skips a picture that has no hash.
    picture=$picture#$wallpaper_hash
  fi
  printf 'editor_enabled: yes\n'
  printf 'wallpaper: %s\n' "$picture"
  printf 'wallpaper_style: centered\n'
  printf 'backdrop: 0a0e12\n'
  printf 'term_background: 800a0e12\n'
  printf 'term_foreground: e2e8ee\n'
  printf 'term_background_bright: 48b3c0\n'
  printf 'term_foreground_bright: 0a0e12\n'
  printf 'interface_branding: %s\n' "$name"
  printf 'interface_branding_colour: 48b3c0\n'
  printf 'interface_help_colour: 94a2b0\n'
  printf 'interface_help_colour_bright: 48b3c0\n'
  printf '\n'
  cat "$work/entries"
}
header 1 > "$work/limine-bios.conf"
header 0 > "$work/limine-uefi.conf"
