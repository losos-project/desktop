# losos-flatpak-leave-archive MACHINE FILE: starts the Flatpak machine, writes
# the list of its apps and what is in its home folder to FILE, as a tar
# archive, and turns it off again (flatpak-leave-machine.sh).
#
# No disk of the computer's is lent for that: the machine's agent hands the
# archive over a piece at a time. Exit status 75 says that no agent answered.

machine=$1
archive=$2
running=/run/losos-machines/$machine.xml

ask() {
  busctl --json=short --timeout=120 call \
    org.losos.Machines /org/losos/Machines org.losos.Machines "$@"
}
work=$(mktemp -d)
cleanup() {
  rm -rf "$work"
  [ ! -e "$running" ] || ask PowerOff s "$machine" > /dev/null || true
}
trap cleanup EXIT

# What the machine's agent answers to a command and its arguments, an object
# that jq makes.
agent() {
  local command=$1 arguments=$2
  shift 2
  command=$(jq -nc "$@" --arg command "$command" "{execute: \$command, arguments: $arguments}")
  ask Agent ssu "$machine" "$command" 60 | jq -r '.data[0]'
}
ask Start s "$machine" > /dev/null

deadline=$((SECONDS + 1200))
until agent guest-ping '{}' > /dev/null 2>&1; do
  [ "$SECONDS" -lt "$deadline" ] || exit 75
  sleep 2
done

# In the machine: the list of apps, then the archive in pieces, each a file in
# memory that waits to be emptied here before the next.
piece=/run/losos-leave/piece
size=8388608
# shellcheck disable=SC2016
pack='set -eo pipefail; export PATH=/run/current-system/sw/bin piece=$1
cd /home/user; flatpak list --app --columns=application > .losos-apps
mkdir -p "${piece%/*}"
tar --create --file=- --exclude=./.cache --exclude=./.local/share/flatpak/repo \
  --exclude=./.local/share/flatpak/app --exclude=./.local/share/flatpak/runtime . |
  split --bytes="$2" --filter="cat > $piece.new; mv $piece.new $piece
    while [ -s $piece ]; do sleep 0.1; done" -'
# shellcheck disable=SC2016
pid=$(agent guest-exec '{path: "/run/current-system/sw/bin/bash", "capture-output": true,
  arg: ["-c", $pack, "pack", $piece, $size]}' \
  --arg pack "$pack" --arg piece "$piece" --arg size "$size" | jq -r .return.pid)

# Its number for the file, or nothing when there is no such file.
# shellcheck disable=SC2016
open() {
  agent guest-file-open '{path: $path, mode: $mode}' --arg path "$piece" --arg mode "$1" |
    jq -r '.return // empty'
}
# shellcheck disable=SC2016
close() { agent guest-file-close '{handle: $handle}' --argjson handle "$1" > /dev/null; }

deadline=$((SECONDS + 7200))
# shellcheck disable=SC2016
until status=$(agent guest-exec-status '{pid: $pid}' --argjson pid "$pid") &&
  [ "$(jq -r .return.exited <<< "$status")" = true ]; do
  [ "$SECONDS" -lt "$deadline" ] || exit 1
  file=$(open r)
  if [ -n "$file" ]; then
    # shellcheck disable=SC2016
    agent guest-file-read '{handle: $handle, count: $size}' \
      --argjson handle "$file" --argjson size "$size" |
      jq -r '.return["buf-b64"]' | base64 -d > "$work/piece"
    close "$file"
  fi
  if [ -s "$work/piece" ]; then
    cat "$work/piece" >> "$archive"
    rm "$work/piece"
    # Opened to be written, it is empty.
    close "$(open w)"
  else
    sleep 0.2
  fi
done
if [ "$(jq -r .return.exitcode <<< "$status")" != 0 ]; then
  jq -r '.return["err-data"] // empty' <<< "$status" | base64 -d >&2 || true
  exit 1
fi

ask ShutDown s "$machine" > /dev/null
deadline=$((SECONDS + 300))
while [ -e "$running" ]; do
  [ "$SECONDS" -lt "$deadline" ] || ask PowerOff s "$machine" > /dev/null
  sleep 2
done
