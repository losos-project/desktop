#!/usr/bin/env bash
# Choose the DRM/KMS device mcsapi's compositor scans out on, and put it in
# /run/losos/kms/device.env for derisk's greeter and session to read.
#
# mcsapi already follows displays plugged into one card (`rescan`, on udev's
# change events), but it picks the seat's primary GPU before asking whether
# that card has a display at all. On a machine whose firmware framebuffer is
# primary, or whose boot card was handed to a VM, the compositor then fails
# with "no connected display" while another card has a monitor on it. This
# picks the card that can actually drive a display, and leaves the choice to
# mcsapi when none can, so its own fallback still runs.
#
# What draws the frame is untouched: mcsapi's KMS backend draws with its GLES
# renderer over EGL/GBM, on the processor by default (Mesa's llvmpipe, see
# docs/rendering.md), and this only changes which card's KMS planes it commits
# through. Software rendering is that same EGL/GBM path, not a separate CPU
# compositor renderer.
set -euo pipefail

sysfs=${LOSOS_KMS_SYSFS:-/sys}
dri=${LOSOS_KMS_DRI:-/dev/dri}
out=${LOSOS_KMS_OUT:-/run/losos/kms/device.env}
forced=${LOSOS_KMS_DEVICE:-}
command=select

usage() {
  cat <<'EOF'
usage: losos-kms [--sysfs DIR] [--dri DIR] [--out FILE] [--device NODE] [select|show]

select  write MCSAPI_DRM_DEVICE=... to FILE, or remove FILE when no card has a
        connected display (the default)
show    print the device in FILE, or "auto"

The path options have LOSOS_KMS_SYSFS, LOSOS_KMS_DRI, LOSOS_KMS_OUT and
LOSOS_KMS_DEVICE equivalents, so the selection can be tested with fake sysfs.
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --sysfs)
      sysfs=$2
      shift 2
      ;;
    --dri)
      dri=$2
      shift 2
      ;;
    --out)
      out=$2
      shift 2
      ;;
    --device)
      forced=$2
      shift 2
      ;;
    select | show)
      command=$1
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      printf 'losos-kms: unknown argument %s\n' "$1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

show() {
  local line=
  if [ -r "$out" ]; then
    IFS= read -r line < "$out" || true
    case "$line" in
      MCSAPI_DRM_DEVICE=*) printf '%s\n' "${line#MCSAPI_DRM_DEVICE=}" ;;
      *) printf 'auto\n' ;;
    esac
  else
    printf 'auto\n'
  fi
}

# Higher scores win. A card with no connected display, no driver or a driver
# that hands it to a VM scores zero and is never chosen. A real GPU on a bus
# comes before the firmware framebuffer, which in turn comes before nothing.
score_card() {
  local dir=$1 name=$2 conn status='' driver='' target='' connected=0 score
  for conn in "$dir/$name"-*; do
    [ -f "$conn/status" ] || continue
    status=$(cat "$conn/status" 2>/dev/null || true)
    if [ "$status" = connected ]; then
      connected=1
      break
    fi
  done
  if [ "$connected" -ne 1 ]; then
    printf '0\n'
    return
  fi

  if [ -e "$dir/device/driver" ]; then
    driver=$(basename "$(readlink -f "$dir/device/driver" 2>/dev/null || printf '%s' "$dir/device/driver")")
  fi
  case "$driver" in
    "" | vfio-pci)
      printf '0\n'
      return
      ;;
    simpledrm)
      score=1
      ;;
    *)
      score=3
      target=$(readlink -f "$dir/device" 2>/dev/null || true)
      case "$target" in
        */devices/platform/*) score=2 ;;
      esac
      ;;
  esac
  printf '%s\n' "$score"
}

boot_flag() {
  local value=
  [ -r "$1/device/boot_vga" ] || {
    printf '0\n'
    return
  }
  value=$(cat "$1/device/boot_vga" 2>/dev/null || true)
  if [ "$value" = 1 ]; then
    printf '1\n'
  else
    printf '0\n'
  fi
}

write_env() {
  local dir tmp
  dir=${out%/*}
  mkdir -p "$dir"
  tmp=$(mktemp "$dir/device.env.XXXXXX")
  printf 'MCSAPI_DRM_DEVICE=%s\n' "$1" > "$tmp"
  chmod 0644 "$tmp"
  mv -f "$tmp" "$out"
}

select_device() {
  local best_path='' best_score=0 best_boot=-1 path name score boot
  if [ -n "$forced" ]; then
    case "$forced" in
      */card[0-9]*) ;;
      *)
        printf 'losos-kms: %s is not a DRM card node\n' "$forced" >&2
        return 2
        ;;
    esac
    name=${forced##*/}
    if [ -e "$dri/$name" ]; then
      write_env "$dri/$name"
      printf 'scanning out on %s (configured)\n' "$dri/$name"
      return 0
    fi
    printf 'losos-kms: %s is not present yet; choosing automatically\n' "$forced" >&2
  fi

  for path in "$sysfs"/class/drm/card[0-9]*; do
    [ -d "$path" ] || continue
    name=${path##*/}
    score=$(score_card "$path" "$name")
    [ "$score" -gt 0 ] || continue
    boot=$(boot_flag "$path")
    if [ "$score" -gt "$best_score" ] ||
      { [ "$score" -eq "$best_score" ] && [ "$boot" -gt "$best_boot" ]; }; then
      best_score=$score
      best_boot=$boot
      best_path="$dri/$name"
    fi
  done

  if [ -n "$best_path" ] && [ -e "$best_path" ]; then
    write_env "$best_path"
    printf 'scanning out on %s (score %s)\n' "$best_path" "$best_score"
  else
    # No usable card now: an env var naming a stale card would stop mcsapi
    # from following a monitor plugged in later. Let it choose instead.
    rm -f "$out"
    printf 'no connected DRM/KMS device; leaving the choice to mcsapi\n'
  fi
}

case "$command" in
  show) show ;;
  select) select_device ;;
esac
