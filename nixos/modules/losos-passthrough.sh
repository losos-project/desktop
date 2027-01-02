# Hands a service machine the PCI devices of the classes it asks for, the
# way Qubes gives sys-net the network cards: each is unbound from its host
# driver and bound to vfio-pci, whose file for it the machine's user is given.
#
#   losos-passthrough choose NAME now|later CLASS...   which go (at boot)
#   losos-passthrough take NAME USER                   before the machine starts
#   losos-passthrough give-back NAME                   once it has stopped
#
# CLASS is as in sysfs, 0x0280. Chosen `now`, a device leaves the host at
# once, and the host never drives it again this boot; `later`, it stays on its
# host driver until the machine starts and comes back when it stops, for a
# machine started only when it is needed (the USB machine).
#
# In /run/losos-service-machines/NAME, `devices` has the address of each, one a
# line, and `devices.cfg` what QEMU reads of them (service-machine-qemu-args.nix).
#
# A device goes only when the IOMMU can fence it: its IOMMU group must hold
# nothing but it, other devices this call takes, and PCI bridges, since
# whatever shares a group shares its DMA. Without an IOMMU, or with a group
# that holds more, the device stays on the host and the caller's fallback
# applies. /run/losos-passthrough/keep lists addresses that never go,
# whichever machine asks: the peripherals' USB machine writes the
# controller with the boot disk or the only keyboard there. A machine with a
# list of its own in /run/losos-passthrough/for, by its name, is given what is
# on it and nothing else, and no other machine gets that.

command=$1
name=$2
shift 2
out=/run/losos-service-machines/$name
keep=/run/losos-passthrough/keep
reserved=/run/losos-passthrough/for
pci=/sys/bus/pci/devices

wanted() {
  local class want
  class=$(cat "$1/class")
  for want in "${classes[@]}"; do
    case $class in "$want"*) mine "${1##*/}" && return 0 ;; esac
  done
  return 1
}

# Whether the lists leave the device $1 to this machine.
mine() {
  if [ -e "$reserved/$name" ]; then
    grep -qxF "$1" "$reserved/$name"
  elif grep -rqsxF "$1" "$reserved"; then
    return 1
  fi
}

kept() {
  [ -e "$keep" ] && grep -qxF "$1" "$keep"
}

driver() {
  [ ! -e "$pci/$1/driver" ] || basename "$(readlink "$pci/$1/driver")"
}

# Has the driver $2 drive the device $1, or whichever the host has for it.
hand() {
  echo "$2" > "$pci/$1/driver_override"
  if [ -n "$(driver "$1")" ] && [ "$(driver "$1")" != "$2" ]; then
    echo "$1" > "$pci/$1/driver/unbind"
  fi
  [ -n "$(driver "$1")" ] || echo "$1" > /sys/bus/pci/drivers_probe
}

# The device as QEMU is told of it: where the host has it, behind a port of its
# own or on the root bus.
describe() {
  local n=$1 addr=$2 bus=pcie.0
  case $(basename "$(dirname "$(readlink -f "$pci/$addr")")") in
    pci*) ;;
    *)
      bus=hostport$n
      printf '[device "%s"]\n  driver = "pcie-root-port"\n  chassis = "%s"\n' "$bus" "$((200 + n))"
      ;;
  esac
  printf '[device "hostdev%s"]\n  driver = "vfio-pci"\n  host = "%s"\n  bus = "%s"\n' "$n" "$addr" "$bus"
}

choose() {
  local when=$1 taken=0 dev addr clean member other
  shift
  classes=("$@")
  mkdir -p "$out"
  : > "$out/devices"
  : > "$out/devices.cfg"

  if [ -z "$(ls -A /sys/kernel/iommu_groups 2>/dev/null)" ]; then
    echo "no IOMMU: $name's devices stay on the host"
    return
  fi
  modprobe vfio-pci

  for dev in "$pci"/*; do
    addr=${dev##*/}
    wanted "$dev" || continue
    if kept "$addr"; then
      echo "$addr: kept on the host"
      continue
    fi
    clean=1
    for member in "$dev"/iommu_group/devices/*; do
      other=${member##*/}
      [ "$other" = "$addr" ] && continue
      case $(cat "$member/class") in 0x0604*) continue ;; esac
      if wanted "$member" && ! kept "$other"; then
        continue
      fi
      clean=0
      echo "$addr: shares its IOMMU group with $other; it stays on the host"
    done
    [ "$clean" = 1 ] || continue

    [ "$when" = later ] || hand "$addr" vfio-pci
    echo "$addr" >> "$out/devices"
    describe "$taken" "$addr" >> "$out/devices.cfg"
    echo "$addr: $(cat "$dev/vendor"):$(cat "$dev/device") goes to $name"
    taken=$((taken + 1))
  done
  echo "$taken device(s) for $name"
}

case $command in
  choose) choose "$@" ;;
  take)
    while read -r addr; do
      hand "$addr" vfio-pci
      chown "$1" "/dev/vfio/$(basename "$(readlink "$pci/$addr/iommu_group")")"
    done < "$out/devices"
    ;;
  give-back)
    while read -r addr; do
      [ "$(driver "$addr")" != vfio-pci ] || hand "$addr" ""
    done < "$out/devices"
    ;;
esac
