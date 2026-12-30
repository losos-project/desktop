# puredarwin show | stop: PureDarwin as a machine of the person's own
# (docs/macos-apps.md#puredarwin). puredarwin.nix sets url, sha256 and
# firmware above this.
#
#   show  starts the machine if it is off and opens its screen in a window.
#         Closing the window leaves the machine running.
#   stop  shuts PureDarwin down, and waits until it is off.
#
# puredarwin.service (macos-apps.nix) runs the other two: `run` makes the
# disk the first time and is QEMU until the machine is off, and `power-off`
# presses the machine's power button.

data=${XDG_DATA_HOME:-$HOME/.local/share}/puredarwin
sockets=${XDG_RUNTIME_DIR:?}/puredarwin
disk=$data/disk.img
download=$data/download.img.zst

notify() {
  notify-send --app-name=macOS --icon=computer "$1" "$2" || true
}

verified() {
  printf '%s  %s\n' "$sha256" "$download" | sha256sum --check --status 2>/dev/null
}

# The disk is the downloaded image with room for apps: the image is 6 GB and
# half full, so its partition and ext4 are grown to 64 GB. The file is sparse
# and takes up what is used.
make_disk() {
  # Not the machine's whole life, so not something its unit wants: the PC
  # stays awake for this alone (stay-awake.nix).
  local awake=losos-stay-awake@puredarwin.service
  systemctl --user --no-block start "$awake" || true
  mkdir -p "$data"
  notify "Setting up PureDarwin" "It is downloading, about 660 MB. Its screen opens when it is ready."
  if ! verified; then
    curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
      --retry 5 --continue-at - --output "$download" "$url"
  fi
  if ! verified; then
    rm -f "$download"
    echo "puredarwin: the download is not the release it should be" >&2
    return 1
  fi
  zstd --decompress --quiet --force --sparse "$download" -o "$disk.new"
  truncate --size=64G "$disk.new"
  sfdisk --quiet --relocate gpt-bak-std "$disk.new"
  echo ', +' | sfdisk --quiet --no-reread --partno 2 "$disk.new"
  # resize2fs cannot see the partition's end, only the file's.
  local start size
  read -r start size < <(partx --show --noheadings --output START,SECTORS --nr 2 "$disk.new")
  local root="$disk.new?offset=$((start * 512))"
  # 1 is "errors were corrected".
  e2fsck -f -p "$root" || [ $? -eq 1 ]
  resize2fs "$root" "${size}s"
  # It cuts the file to the file system's size, forgetting the offset, and
  # PureDarwin leaves out a partition that ends after its disk.
  truncate --size 64G "$disk.new"
  sfdisk --quiet --relocate gpt-bak-std "$disk.new"
  e2fsck -f -p "$root"
  cp --no-preserve=mode "$firmware/edk2-i386-vars.fd" "$data/firmware.fd"
  mv "$disk.new" "$disk"
  rm -f "$download"
  systemctl --user --no-block stop "$awake" || true
}

run() {
  [ -e "$disk" ] || make_disk
  mkdir -p "$sockets"

  local memory cores
  memory=$(awk '/^MemTotal:/ { print int($2 / 1024 / 2) }' /proc/meminfo)
  memory=$((memory < 2048 ? 2048 : memory > 8192 ? 8192 : memory))
  cores=$(($(nproc) / 2))
  cores=$((cores < 2 ? 2 : cores > 8 ? 8 : cores))

  # Without KVM it is emulated, slowly. PureDarwin's own runner emulates this
  # processor, which it says is known to work.
  local cpu=(-accel tcg -cpu "IvyBridge,vendor=GenuineIntel")
  if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
    cpu=(-accel kvm -cpu host)
  fi

  # passt rather than QEMU's `user`, whose guests reach every service on this
  # PC's 127.0.0.1 at 10.0.2.2. The addresses are `user`'s own. The one thing
  # let through to this PC is DNS: DHCP names 10.0.2.3, passt forwards those
  # queries to resolved on loopback, and the guest still cannot reach it.
  local net=address=10.0.2.15,netmask=255.255.255.0,gateway=10.0.2.2,mtu=1500
  net+=,map-host-loopback=none,dns=10.0.2.3,dns-forward=10.0.2.3,dns-host=127.0.0.53

  exec qemu-system-x86_64 -name PureDarwin -machine q35 "${cpu[@]}" \
    -m "$memory" -smp "$cores" -vga std -display none \
    -fw_cfg name=opt/ovmf/X-PciMmio64Mb,string=2048 \
    -drive if=pflash,format=raw,readonly=on,file="$firmware/edk2-x86_64-code.fd" \
    -drive if=pflash,format=raw,file="$data/firmware.fd" \
    -device ich9-ahci,id=ahci -device ide-hd,drive=root,bus=ahci.0 \
    -drive id=root,if=none,format=raw,discard=unmap,file="$disk" \
    -device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-tablet,bus=xhci.0 \
    -audiodev spice,id=sound -device intel-hda -device hda-duplex,audiodev=sound \
    -nic "passt,model=virtio-net-pci,$net" \
    -spice unix=on,addr="$sockets/screen",disable-ticketing=on \
    -qmp unix:"$sockets/control",server=on,wait=off
}

show() {
  # A machine that crashed leaves a screen that looks ready.
  systemctl --user --quiet is-active puredarwin.service || rm -f "$sockets/screen"
  systemctl --user start puredarwin.service
  until [ -S "$sockets/screen" ]; do
    if ! systemctl --user --quiet is-active puredarwin.service; then
      notify "PureDarwin could not start" "See journalctl --user -u puredarwin."
      exit 1
    fi
    sleep 1
  done
  exec remote-viewer --title PureDarwin "spice+unix://$sockets/screen"
}

stop() {
  systemctl --user stop puredarwin.service
}

# systemd ends QEMU once this returns, so it waits for the shutdown.
power_off() {
  printf '%s\n' '{"execute":"qmp_capabilities"}' '{"execute":"system_powerdown"}' |
    socat -t 2 - "UNIX-CONNECT:$sockets/control" >/dev/null
  tail --pid="${MAINPID:?}" --follow /dev/null
}

case "${1:-show}" in
  show | run | stop) "${1:-show}" ;;
  power-off) power_off ;;
  *)
    echo "usage: puredarwin show | stop" >&2
    exit 2
    ;;
esac
