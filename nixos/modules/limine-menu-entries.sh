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

# One entry: its title, then its other lines.
entry() {
  printf '/%s\n    comment: %s\n' "$1" "$1"
  shift
  printf '    %s\n' "$@"
  printf '\n'
}

# The entries of one UKI, one for each firmware. The title is the comment
# people read. LoaderEntrySelected is derived from it and is not the UKI's
# file name; trial and bless find the file by this system's version instead.
# The second argument is empty, or the second line of the .cmdline file
# (uki-files.nix): the number of a command line in the UKI, and what it adds.
entries_for() {
  local title=$1 extra=$2 cmdline
  entry "$title" 'protocol: efi' "path: $dir/$file" \
    ${extra:+"cmdline: ${extra%% *}"} 'if_fw_type: UEFI'

  # The UKI's command line with root already named for a BIOS boot.
  # losos.esp is this disk's ESP, which the file cannot know.
  [ "$bios" = 1 ] && [ -f "$cmdfile" ] && [ -f "$work/${id}_$version.linux" ] || return 0
  cmdline="$(head -n 1 "$cmdfile")${extra:+ ${extra#* }} losos.esp=$esp_uuid losos.uki=$file"
  entry "$title" 'protocol: linux' "path: $dir/${id}_$version.linux" \
    "module_path: $dir/${id}_$version.initrd" "cmdline: $cmdline" 'if_fw_type: BIOS'
}

{
  count=0
  while IFS='|' read -r spent version left file uuid on_esp; do
    [ -n "$file" ] || continue
    [ -n "$spent" ] || continue
    count=$((count + 1))
    title="$name $version"
    [ "$left" != 0 ] || title="$title (failed to start)"
    dir="guid($uuid):/EFI/Linux"
    [ "$on_esp" != 1 ] || dir="boot():/EFI/Linux"
    cmdfile=$work/${id}_$version.cmdline

    # Only the running system knows whether schizo mode is on: an installer
    # writes another disk's menu. A UKI from before there were two command
    # lines has no second line, and would not start with one asked for.
    if [ "$mode" = --esp ] && [ -n "$schizo" ] && [ -e "$schizo" ] && [ -f "$cmdfile" ]; then
      extra=$(sed -n 2p "$cmdfile")
      if [[ $extra =~ ^@[0-9]+\ . ]]; then
        entries_for "$title" "$extra"
        title="$title (standard kernel settings)"
      fi
    fi
    entries_for "$title" ""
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
