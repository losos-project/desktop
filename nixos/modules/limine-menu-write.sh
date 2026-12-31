install_wallpaper() {
  local dest=$1
  mkdir -p "$dest/limine" "$dest/EFI/BOOT" "$dest/EFI/losos"
  cp "$wallpaper_src" "$dest/limine/salmon.png"
  cp "$work/limine-bios.conf" "$dest/limine.conf"
  cp "$work/limine-uefi.conf" "$dest/EFI/BOOT/limine.conf"
  cp "$work/limine-uefi.conf" "$dest/EFI/losos/limine.conf"
}

# The newest release's Limine, which sysupdate wrote to EFI/losos, in place of
# the one the disk was laid out with. CI signs that file and not the copy in
# the installer's store, which shim refuses with Secure Boot on (limine.nix).
install_loader() {
  local at=$1 name dir
  [ -n "$loader" ] || return 0
  name=$(mdir -b -i "$at" "::/EFI/losos/${id}_*_limine.efi" 2>/dev/null | sed 's|.*/||' | sort -V | tail -n 1 || true)
  [ -n "$name" ] || return 0
  mcopy -n -i "$at" "::/EFI/losos/$name" "$work/limine.efi"
  for dir in BOOT losos; do
    mcopy -o -i "$at" "$work/limine.efi" "::/EFI/$dir/$loader"
  done
}

if [ "$mode" = --esp ]; then
  esp=$(cat "$work/esp-mount")
  install_wallpaper "$esp"
  # Now, and not half a minute later: a power cut until then would leave a
  # menu that names a UKI by the name it had before (limine-tries.nix).
  sync --file-system "$esp"
else
  offset=$(cat "$work/esp-offset")
  for dir in ::/limine ::/EFI ::/EFI/BOOT ::/EFI/losos; do
    mmd -D s -i "$target@@$offset" "$dir" 2>/dev/null || true # -D s: mmd asks on /dev/tty about one that is there
  done
  mcopy -o -i "$target@@$offset" "$wallpaper_src" ::/limine/salmon.png
  mcopy -o -i "$target@@$offset" "$work/limine-bios.conf" ::/limine.conf
  mcopy -o -i "$target@@$offset" "$work/limine-uefi.conf" ::/EFI/BOOT/limine.conf
  mcopy -o -i "$target@@$offset" "$work/limine-uefi.conf" ::/EFI/losos/limine.conf
  install_loader "$target@@$offset"
  if [ "$bios" = 1 ] && [ -f "$limine/share/limine/limine-bios.sys" ]; then
    mcopy -o -i "$target@@$offset" "$limine/share/limine/limine-bios.sys" ::/limine-bios.sys
    idx=$(jq -r '
      .partitiontable.partitions
      | to_entries[]
      | select(.value.type | ascii_downcase == "21686148-6449-6e6f-744e-656564454649")
      | .key + 1
    ' "$work/table.json" | head -n 1)
    if [ -n "$idx" ]; then
      "$limine/bin/limine" bios-install "$target" "$idx"
    fi
  fi
fi
