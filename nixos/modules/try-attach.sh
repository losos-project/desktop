set -euo pipefail

# Poll until $1 exists, for two minutes, saying once what is awaited and
# what is there if it never turns up. The initrd gets here before the drive
# does: a CD-ROM behind ata_piix or a USB stick shows up seconds after udev's
# coldplug has finished, and an emulated or slow machine takes far longer. A
# mount at once would fail with "Can't lookup blockdev" and take the boot with
# it, and so would a by-partuuid start job that nobody told to wait.
wait_for() {
  local path=$1 what=$2 tries=0
  while [ ! -e "$path" ]; do
    if [ "$tries" -eq 0 ]; then
      echo "losos-try-attach: waiting for $what"
    elif [ "$tries" -ge 240 ]; then
      echo "losos-try-attach: $what did not appear" >&2
      lsblk -o NAME,FSTYPE,LABEL,PARTUUID,SIZE >&2 || true
      exit 1
    fi
    sleep 0.5
    tries=$((tries + 1))
  done
}

label=
esp=
for word in $(< /proc/cmdline); do
  case "$word" in
    losos.iso=*) label=${word#losos.iso=} ;;
    losos.esp=*) esp=${word#losos.esp=} ;;
  esac
done
if [ -z "$label" ]; then
  echo "losos-try-attach: no losos.iso= on the command line" >&2
  exit 1
fi

medium="/dev/disk/by-label/$label"
wait_for "$medium" "the medium $label"
echo "losos-try-attach: found the medium $medium"

work=/run/losos-try
mkdir -p "$work/iso" "$work/image"
mount -t iso9660 -o ro "$medium" "$work/iso"
squashfs="$work/iso/try.squashfs"
if [ ! -f "$squashfs" ]; then
  echo "losos-try-attach: $squashfs is missing" >&2
  exit 1
fi

# Keep the raw disk in a compressed filesystem. A loop device can read a file
# in squashfs directly, and no userspace NBD daemon has to stay alive across
# the switch into the desktop.
imageLoop=$(losetup --find --show --read-only "$squashfs")
mount -t squashfs -o ro "$imageLoop" "$work/image"
image=
for candidate in "$work/image"/*.raw; do
  if [ -f "$candidate" ]; then
    image=$candidate
    break
  fi
done
if [ -z "$image" ]; then
  echo "losos-try-attach: no raw disk in $squashfs" >&2
  exit 1
fi

origin=$(losetup --find --show --read-only "$image")
sectors=$(blockdev --getsize "$origin")
truncate --size=$((sectors * 512)) "$work/cow"
cow=$(losetup --find --show "$work/cow")
dmsetup create losos-try --table "0 $sectors snapshot $origin $cow N 64"

# A dm device holding a GPT does not get partition nodes by itself. Put a
# partition-scanning loop device on top of the snapshot so the kernel makes
# real partitions (/dev/loopNp1 ...), udev gives them the usual by-partuuid
# and by-partlabel links and ID_PART_ENTRY_* properties, and repart can still
# add partitions later. loop.max_part does not matter because --partscan sets
# the flag for this device only.
losetup --find --partscan /dev/mapper/losos-try
echo "losos-try-attach: snapshot of $image attached"

# Wait here for the snapshot's ESP so a missing one is reported now instead of
# becoming a 90 s by-partuuid start job timeout.
if [ -n "$esp" ]; then
  wait_for "/dev/disk/by-partuuid/$esp" "the Try disk's ESP $esp"
  echo "losos-try-attach: the Try disk's ESP $esp is there"
fi
