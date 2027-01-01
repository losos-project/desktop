# Rewrite limine.conf from the UKIs on a disk.
#
#   losos-limine-menu --esp /efi
#   losos-limine-menu --disk /dev/vda
#
# Limine has no script and no glob, so the menu is this file. The newest UKI
# with tries left is first. A BIOS entry starts the kernel and initrd beside
# the UKI; a UEFI entry chainloads the UKI. With LOSOS_BIOS=1, a disk that
# has a BIOS boot partition also gets Limine's boot code.
#
# While schizo mode is on (the file LOSOS_SCHIZO names), a UKI that carries
# its kernel settings (uki.nix) starts with them, and has a second entry
# without them after it, for a PC that does not start that way.
set -eu
export MTOOLS_SKIP_CHECK=1

id=${LOSOS_ID:?}
name=${LOSOS_NAME:?}
bios=${LOSOS_BIOS:-0}
limine=${LOSOS_LIMINE:?}
wallpaper_src=${LOSOS_WALLPAPER:?}
schizo=${LOSOS_SCHIZO:-}
loader=${LOSOS_LOADER:-} # the name shim starts Limine by, or empty without shim

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
: > "$work/ukilist"
: > "$work/skipped"

# version, tries left (empty when uncounted), file name, partition uuid, on-esp
add_uki() {
  local base=$1 uuid=$2 on_esp=$3
  local version left
  if [[ $base =~ ^${id}_([^/+_]+)(\+([0-9]+)(-[0-9]+)?)?\.efi$ ]]; then
    version=${BASH_REMATCH[1]}
    left=${BASH_REMATCH[3]}
  else
    return 0
  fi
  # '|' rather than a tab: bash read collapses empty IFS-whitespace fields,
  # and an uncounted UKI has an empty try count. A collapsed field shifts
  # the partition UUID into the file name and the entry does not load.
  printf '%s|%s|%s|%s|%s\n' "$version" "$left" "$base" "$uuid" "$on_esp" >> "$work/ukilist"
}

scan_tree() {
  local dir=$1 uuid=$2 on_esp=$3
  local file base version
  [ -d "$dir" ] || return 0
  for file in "$dir/${id}_"*.efi; do
    [ -f "$file" ] || continue
    base=$(basename "$file")
    if [[ ! $base =~ ^${id}_([^/+_]+)(\+([0-9]+)(-[0-9]+)?)?\.efi$ ]]; then
      printf '%s\n' "$base" >> "$work/skipped"
      continue
    fi
    version=${BASH_REMATCH[1]}
    add_uki "$base" "$uuid" "$on_esp"
    if [ -f "$dir/${id}_$version.cmdline" ]; then
      cp "$dir/${id}_$version.cmdline" "$work/${id}_$version.cmdline"
    fi
    if [ -f "$dir/${id}_$version.linux" ]; then
      touch "$work/${id}_$version.linux"
    fi
  done
}

# Only names and .cmdline files are read, the rest are empty stand-ins: UKIs
# are hundreds of MiB, and mtools took minutes copying them off a slow disk.
copy_out() {
  local disk=$1 offset=$2 dest=$3 path
  { mdir -b -i "$disk@@$offset" ::/EFI/Linux ::/EFI/Microsoft/Boot/bootmgfw.efi 2>/dev/null || true; } |
    while IFS= read -r path; do
      mkdir -p "$dest$(dirname "${path#::}")"
      case $path in *.cmdline) mcopy -n -i "$disk@@$offset" "$path" "$dest${path#::}" ;; *) : > "$dest${path#::}" ;; esac
    done
}

pull_disk() {
  local disk=$1
  sfdisk --json "$disk" > "$work/table.json"
  jq -r '
    .partitiontable as $t
    | $t.partitions[]
    | select((.type | ascii_downcase) == "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
          or (.type | ascii_downcase) == "bc13c2ff-59e6-4262-a352-b275fd6f7172")
    | "\(.start * $t.sectorsize)\t\(.uuid | ascii_downcase)\t\(.type | ascii_downcase)"
  ' "$work/table.json" > "$work/parts"
  local offset uuid type dest on_esp
  while IFS=$'\t' read -r offset uuid type; do
    [ -n "$offset" ] || continue
    dest=$work/part-$uuid
    copy_out "$disk" "$offset" "$dest"
    on_esp=0
    if [ "$type" = c12a7328-f81f-11d2-ba4b-00a0c93ec93b ]; then
      on_esp=1
      printf '%s\n' "$offset" > "$work/esp-offset"
      printf '%s\n' "$uuid" > "$work/esp-uuid"
    fi
    if [ -d "$dest/EFI/Linux" ]; then
      scan_tree "$dest/EFI/Linux" "$uuid" "$on_esp"
    fi
    if [ -f "$dest/EFI/Microsoft/Boot/bootmgfw.efi" ]; then
      printf 1 > "$work/windows"
    fi
  done < "$work/parts"
}

# The PARTUUID of the partition mounted at $1. gpt-auto mounts the ESP behind
# an automount, so findmnt prints two rows for it and the autofs one is empty.
# Taking both would put a newline into the uuid and break every record below.
part_uuid() {
  findmnt --noheadings --output PARTUUID --target "$1" | tr A-F a-f | grep -m1 . || true
}

pull_esp() {
  local esp=$1 boot buuid
  local uuid
  uuid=$(part_uuid "$esp")
  printf '%s\n' "$uuid" > "$work/esp-uuid"
  printf '%s\n' "$esp" > "$work/esp-mount"
  scan_tree "$esp/EFI/Linux" "$uuid" 1
  boot=$(bootctl --print-boot-path 2>/dev/null || printf '%s' "$esp")
  if [ "$boot" != "$esp" ] && [ -d "$boot/EFI/Linux" ]; then
    buuid=$(part_uuid "$boot")
    scan_tree "$boot/EFI/Linux" "$buuid" 0
  fi
}

# image.nix and the installer pass the disk alone.
if [ $# -eq 1 ] && [ "$1" != --esp ] && [ "$1" != --disk ]; then
  set -- --disk "$1"
fi
mode=${1:?--esp or --disk}
target=${2:?a path}
case $mode in
  --esp) pull_esp "$target" ;;
  --disk)
    # mtools reads the whole-disk device, so drop its stale cached pages
    # (the ESP is unmounted). No sync: it would wait on every dirty page.
    if [ -b "$target" ]; then
      blockdev --flushbufs "$target" 2>/dev/null || true
    fi
    pull_disk "$target"
    ;;
  *) echo "usage: losos-limine-menu --esp DIR | --disk DEVICE" >&2; exit 2 ;;
esac

esp_uuid=$(cat "$work/esp-uuid" 2>/dev/null || true)
[ -n "$esp_uuid" ] || { echo "losos-limine-menu: no ESP on $target" >&2; exit 1; }
