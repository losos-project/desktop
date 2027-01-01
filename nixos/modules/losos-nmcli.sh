# `nmcli` on the host (network-machine-calls.nix): of the network machine, of
# the host's own NetworkManager, or of both.
#
# Which of them has a card is the card's to say. The machine has those the
# IOMMU can fence off, and every USB one, also on a PC without an IOMMU. The
# host keeps the others, and one that is plugged into PCI Express while the PC
# runs. With cards in both places a listing is both's, and anything else goes
# to the one that has the card or the connection it names.
#
# The host's own NetworkManager is connected as long as its link to the machine
# is up, also on a PC without a card. So whether the PC is online is the host's
# to say only while a card it kept is connected, and the machine's otherwise.
#
#   MACHINE_CARDS  the PCI devices the machine was given, one a line
#   NETWORK_CARDS  the host's network interfaces, a folder each
#   HOST_NMCLI     NetworkManager's own

machine() { losos-vm-call call nmcli "$@"; }
host() { "$HOST_NMCLI" "$@"; }

general() {
  local names
  names=$(IFS='|' && echo "${ours[*]}")
  if [ -n "$names" ] && host -g DEVICE,STATE device | grep -E "^($names):connected" >/dev/null; then
    host "$@"
  else
    timeout 10 losos-vm-call call nmcli "$@"
  fi
}

mapfile -t theirs < <(timeout 10 losos-vm-call call nmcli -g DEVICE device 2>/dev/null)
ours=()
for card in "$NETWORK_CARDS"/*; do
  [ ! -e "$card/device" ] || ours+=("${card##*/}")
done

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

# The machine had cards when the PC started: its answer counts also while it
# cannot give one.
if [ "${#ours[@]}" = 0 ] && { [ "${#theirs[@]}" -gt 0 ] || [ -s "$MACHINE_CARDS" ]; }; then
  machine "$@"
  exit
elif [ "${#theirs[@]}" = 0 ] && [ ! -s "$MACHINE_CARDS" ]; then
  case "${words[*]}" in
    general | "general status") general "$@" ;;
    *) host "$@" ;;
  esac
  exit
fi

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
  "" | general | "general status") general "$@" ;;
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
