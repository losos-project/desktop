# ../linux-systems.nix, which has what this needs in its environment.
export HOME=$PWD XDG_RUNTIME_DIR=$PWD/run PATH=$STAND_INS/bin:$PATH
trap 'echo "steps.sh: line $LINENO failed" >&2; cat ./*.log told >&2' ERR
touch told
echo 9000000000 > free
data=$HOME/.local/share/ubuntu-app-support

ubuntu() { "$PROGRAM" ubuntu "$@"; }
state() { ubuntu status | jq -r .state; }
wait_for() {
  for _ in $(seq 300); do
    [ "$(state)" != "$1" ] || return 0
    sleep 0.2
  done
  ubuntu status
  cat ./*.log
  exit 1
}
fails() { if "$@"; then echo "this should have failed: $*" >&2; exit 1; fi; }

[ "$(state)" = new ]
fails ubuntu start

# Without room nothing is downloaded.
echo 1000000000 > free
ubuntu setup
wait_for failed
ubuntu status | grep 'needs 8.0 GB of free space'
fails grep ^curl told
echo 9000000000 > free

# A download that is not what it should be is not kept.
echo "00 download" > sum
ubuntu setup
wait_for failed
ubuntu status | grep 'did not arrive'
# The line breaks after every 100 MB (stand-in.sh).
bytes=$(grep -A 4 'System::Ubuntu => Self' "$IMAGE" | sed -n 's/.*bytes: \(.*\),/\1/p' | tr -d _)
[ "$(grep -c ^curl told)" = "$(((bytes + 99999999) / 100000000))" ]
fails ls "$data/download.qcow2"

# Neither is one that is, once the machine has started.
grep -A 4 'System::Ubuntu => Self' "$IMAGE" | sed -n 's/.*sha256: "\(.*\)".*/\1  download/p' > sum
[ -s sum ]
ubuntu setup
wait_for running
for _ in $(seq 50); do [ ! -e "$data/download.qcow2" ] || sleep 0.1; done
fails ls "$data/download.qcow2"
grep "qemu-img resize --quiet -f qcow2 .*/disk.new 64G" told

# The machine: this PC's 127.0.0.1 is out of its reach and the resolver in it,
# the CD is its own, and its screen and any network port are nobody's.
qemu=$(grep ^qemu-system told | tail -n 1)
has() { grep -qF -e "$1" <<< "$qemu" || { echo "not told: $1" >&2; exit 1; }; }
has map-host-loopback=none
has dns=10.0.2.3,dns-forward=10.0.2.3,dns-host=127.0.0.53
has "$LINUX_SYSTEMS_SEEDS/ubuntu.iso"
has "file=$data/disk.qcow2"
has vhost-user-vsock-pci
has "-display none"
fails grep -e -vnc -e hostfwd <<< "$qemu"
grep '^virtiofsd --shared-dir /nix/store --readonly' told
[ "$(readlink "$XDG_RUNTIME_DIR/ubuntu-app-support/vsock_7352")" = "$XDG_RUNTIME_DIR/losos-app-machine/sound" ]

ubuntu stop
[ "$(state)" = off ]

# It is set up once, and a PC without a card is no reason not to start.
touch card
: > told
ubuntu setup
ubuntu start
[ "$(state)" = running ]
[ "$(grep -c ^qemu-system told)" = 1 ]
fails grep -e ^curl -e virtio-gpu told
ubuntu stop

for system in ubuntu fedora; do
  mkdir "$system"
  xorriso -osirrox on -indev "$LINUX_SYSTEMS_SEEDS/$system.iso" -extract / "$system"
  xorriso -indev "$LINUX_SYSTEMS_SEEDS/$system.iso" -pvd_info 2>&1 | grep "Volume Id *: cidata"
  cloud-init schema --config-file "$system/user-data"
  shellcheck --shell=sh "$system/prepare"
  sh -n "$system/serve"
  server=$(sed -n 's/^exec //p' "$system/serve")
  [ -x "$server" ]
  desktop-file-validate "$system"/applications/*.desktop
  # Its terminal's window is not called after the program.
  name=$(sed -n 's/^Name=//p' "$system/applications/foot.desktop")
  grep -qxF "Exec=foot \"--title=$name\"" "$system/applications/foot.desktop"
done
