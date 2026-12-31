# `nmcli` on the host (network-machine-calls.nix): of the network machine, of
# the host's own NetworkManager, or of both.
#
# Which of them has a card is the card's to say. The machine has those the
# IOMMU can fence off, and every USB one, also on a PC without an IOMMU. The
# host keeps the others, and one that is plugged into PCI Express while the PC
# runs. With cards in both places a listing is both's, and anything else goes
# to the one that has the card or the connection it names.
#
#   MACHINE_CARDS  the PCI devices the machine was given, one a line
#   HOST_NMCLI     NetworkManager's own

machine() { losos-vm-call call nmcli "$@"; }
host() { "$HOST_NMCLI" "$@"; }

mapfile -t theirs < <(timeout 10 losos-vm-call call nmcli -g DEVICE device 2>/dev/null)
ours=()
for card in /sys/class/net/*; do
  [ ! -e "$card/device" ] || ours+=("${card##*/}")
done

# The machine had cards when the PC started: its answer counts also while it
# cannot give one.
if [ "${#ours[@]}" = 0 ] && { [ "${#theirs[@]}" -gt 0 ] || [ -s "$MACHINE_CARDS" ]; }; then
  machine "$@"
  exit
elif [ "${#theirs[@]}" = 0 ] && [ ! -s "$MACHINE_CARDS" ]; then
  host "$@"
  exit
fi

# The words after nmcli's own options: what is asked for.
words=("$@")
while [ "${#words[@]}" -gt 0 ]; do
  case ${words[0]} in
    -f | --fields | -g | --get-values | -w | --wait | -c | --colors | -m | --mode)
      words=("${words[@]:2}")
      ;;
    -*) words=("${words[@]:1}") ;;
    *) break ;;
  esac
done

for word in "${words[@]}"; do
  for card in "${ours[@]}"; do
    if [ "$word" = "$card" ]; then
      host "$@"
      exit
    fi
  done
  for card in "${theirs[@]}"; do
    if [ "$word" = "$card" ]; then
      machine "$@"
      exit
    fi
  done
done

both() {
  local status=0
  machine "$@" || status=$?
  host "$@" && status=0
  return "$status"
}

case "${words[*]}" in
  # The host's own is connected as long as its link to the machine is up, so
  # it is asked for its cards instead.
  "" | general | "general status")
    state=$(machine -g STATE general 2>/dev/null) || state=
    if [ "$state" != connected ] &&
      host -g DEVICE,STATE device | grep -qE "^($(IFS='|' && echo "${ours[*]}")):connected"; then
      host "$@"
    else
      machine "$@"
    fi
    ;;
  device | "device status" | connection | "connection show" | "radio wifi on" | "radio wifi off")
    both "$@"
    ;;
  monitor)
    machine "$@" &
    host "$@" &
    trap 'kill $(jobs -p) 2>/dev/null' EXIT
    wait -n
    ;;
  "connection "*)
    # By its UUID or name, which only the one that keeps it knows.
    named=("${words[@]:2}")
    case ${named[0]:-} in uuid | id) named=("${named[@]:0:2}") ;; *) named=("${named[@]:0:1}") ;; esac
    if [ "${words[1]}" != add ] && host connection show "${named[@]}" >/dev/null 2>&1; then
      host "$@"
    else
      machine "$@"
    fi
    ;;
  *) machine "$@" ;;
esac
