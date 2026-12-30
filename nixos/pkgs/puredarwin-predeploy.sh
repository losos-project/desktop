# puredarwin-predeploy DISK: puts what shows PureDarwin's apps in windows of
# their own onto its disk, before it starts (docs/macos-apps.md#puredarwin).
# puredarwin-predeploy.nix sets kext, plugins, waypipe, server and service.
#
# The disk is a file of the person's, and nothing here needs root: debugfs and
# mtools read and write the file systems in it. PureDarwin must be off. Doing
# it again does no harm, and brings a disk what a newer LosOS has.

disk=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Where a partition starts, in bytes.
offset() {
  echo $(($(partx --show --noheadings --output START --nr "$1" "$disk") * 512))
}
esp="$disk@@$(offset 1)"
root="$disk?offset=$(offset 2)"

# One command for the root file system. debugfs says that something went
# wrong, but its exit status does not.
ext4() {
  debugfs "${@:2}" -R "$1" "$root" 2>"$work/errors"
  if grep -v '^debugfs [0-9]' "$work/errors" >&2; then
    return 1
  fi
}

# Puts a file there, in the place of one that is.
put() {
  local file=$1 to=$2 mode=$3 folder='' part
  while IFS= read -r -d / part; do
    [ -n "$part" ] || continue
    folder+=/$part
    ext4 "stat $folder" >/dev/null 2>&1 || ext4 "mkdir $folder" -w >/dev/null
  done <<<"$to"
  ext4 "rm $to" -w >/dev/null 2>&1 || true
  ext4 "write $file $to" -w >/dev/null
  ext4 "set_inode_field $to mode 0100$mode" -w
  ext4 "set_inode_field $to uid 0" -w
  ext4 "set_inode_field $to gid 0" -w
}

# 1 is "errors were corrected", such as the journal of a machine that crashed.
e2fsck -f -p "$root" >"$work/e2fsck" || [ $? -eq 1 ] || {
  cat "$work/e2fsck" >&2
  exit 1
}

# PureDarwin's boot loader starts one file, which has the kernel and its
# extensions in it, so that file is made again with one extension more. The
# others are the disk's own, in the order of PureDarwin's own script for this.
# LososVsock comes last: all the rest then stay at the addresses they had.
ext4 "rdump /System/Library/Extensions $work" 2>/dev/null || true
ext4 "dump /System/Library/Kernels/kernel $work/kernel"
ext4 "dump /usr/sbin/pd-rebuild-kc $work/list"
parts=()
while IFS= read -r name; do
  parts+=(-kext "$work/Extensions/$name")
done < <(sed -n 's|.* -kext ".KEXTS/\([A-Za-z0-9]*\.kext\)"$|\1|p' "$work/list")
[ ${#parts[@]} -gt 0 ]
parts+=(-kext "$kext")
for plugin in "$plugins"/*; do
  parts+=(-codeless "$plugin")
done
kc-builder -kernel "$work/kernel" "${parts[@]}" -o "$work/joined" &>"$work/kc-builder" || {
  cat "$work/kc-builder" >&2
  exit 1
}

# The rest of PureDarwin's extensions are in a second file, which the kernel
# loads if it names the first by its ID. Since they still fit, the new first
# file keeps the ID the old one had.
id() {
  LC_ALL=C grep --text --after-context=1 "<key>$2</key>" "$1" |
    LC_ALL=C sed -n 's|.*<data>\([A-Za-z0-9+/=]*\)</data>.*|\1|p' | head -n 1
}
ext4 "dump /Library/KernelCollections/AuxiliaryKernelExtensions.kc $work/second"
old=$(id "$work/second" _BootKCID)
new=$(id "$work/joined" _PrelinkKCID)
[ -n "$old" ] && [ ${#old} -eq ${#new} ]
LC_ALL=C sed -i "s|$new|$old|" "$work/joined"

library=/usr/local/libexec/losos
put "$server" $library/darwin-app-server 755
put "$waypipe" $library/waypipe 755
put "$service" /Library/LaunchDaemons/org.losos.apps.plist 644
mcopy -o -i "$esp" "$work/joined" ::/EFI/BOOT/kernel
