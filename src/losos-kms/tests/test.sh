#!/usr/bin/env bash
# Selection tests against a fake sysfs: no root, no DRM device, no display.
# Run with: bash src/losos-kms/tests/test.sh
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
bin=${LOSOS_KMS_BIN:-$here/losos-kms.sh}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
sysfs=$tmp/sys
dri=$tmp/dri
out=$tmp/run/device.env

fresh() {
  rm -rf "$sysfs" "$dri" "$tmp/run"
  mkdir -p "$sysfs/class/drm" "$sysfs/devices/platform" "$sysfs/devices/pci0000:00" "$dri"
}

# mkcard NAME BUS DRIVER CONNECTED BOOT
mkcard() {
  local name=$1 bus=$2 driver=$3 connected=$4 boot=$5
  local card="$sysfs/class/drm/$name"
  local dev
  mkdir -p "$card/$name-HDMI-A-1"
  printf '%s\n' "$connected" > "$card/$name-HDMI-A-1/status"
  : > "$dri/$name"
  if [ "$bus" = platform ]; then
    dev="$sysfs/devices/platform/$name"
  else
    dev="$sysfs/devices/pci0000:00/$name"
  fi
  mkdir -p "$dev"
  ln -s "$dev" "$card/device"
  mkdir -p "$sysfs/bus/$bus/drivers/$driver"
  ln -s "$sysfs/bus/$bus/drivers/$driver" "$dev/driver"
  if [ "$boot" = 1 ]; then
    printf '1\n' > "$dev/boot_vga"
  fi
}

run_select() {
  LOSOS_KMS_SYSFS="$sysfs" LOSOS_KMS_DRI="$dri" LOSOS_KMS_OUT="$out" \
    "$bin" --sysfs "$sysfs" --dri "$dri" --out "$out" "$@" select >/dev/null
}

choose() {
  LOSOS_KMS_SYSFS="$sysfs" LOSOS_KMS_DRI="$dri" LOSOS_KMS_OUT="$out" \
    "$bin" --sysfs "$sysfs" --dri "$dri" --out "$out" show
}

expect() {
  local got=$1 want=$2 label=$3
  if [ "$got" != "$want" ]; then
    printf 'FAIL %s: got %s, want %s\n' "$label" "$got" "$want" >&2
    exit 1
  fi
  printf 'ok   %s\n' "$label"
}

# A connected real card wins over the firmware framebuffer and over the boot
# card with nothing plugged into it; a card in a VM is not a candidate.
fresh
mkcard card0 platform simpledrm connected 0
mkcard card1 pci i915 disconnected 1
mkcard card2 pci i915 connected 0
mkcard card3 pci vfio-pci connected 0
run_select
expect "$(choose)" "$dri/card2" "connected bus card before framebuffer and boot card"

# Unplugging that card falls back to a working framebuffer, not the VFIO card.
printf 'disconnected\n' > "$sysfs/class/drm/card2/card2-HDMI-A-1/status"
run_select
expect "$(choose)" "$dri/card0" "unplug falls back to the framebuffer"

# An explicit device wins even when it has no display of its own: an operator
# can point the compositor at a card mcsapi would not pick on its own.
run_select --device "$dri/card1"
expect "$(choose)" "$dri/card1" "configured device overrides the scan"

# With nothing connected the env file goes away, so mcsapi's own fallback is
# still free to follow a monitor plugged in after this run.
fresh
mkcard card0 pci i915 disconnected 1
run_select
if [ -e "$out" ]; then
  printf 'FAIL stale env file with no connected display\n' >&2
  exit 1
fi
expect "$(choose)" auto "no connected display leaves the choice to mcsapi"

# Two eligible cards: the one the firmware booted from wins the tie.
fresh
mkcard card0 pci i915 connected 0
mkcard card1 pci i915 connected 1
run_select
expect "$(choose)" "$dri/card1" "boot card wins a tie"

printf 'all losos-kms selection tests passed\n'
