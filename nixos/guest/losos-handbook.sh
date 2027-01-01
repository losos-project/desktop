# Opens the handbook in the Danube machine: the host sends this to the guest
# agent, which runs it as root (nixos/modules/handbook.sh).
#
# The pages come with the machine's disc (nixos/pkgs/danube-handbook.nix), so
# they are those of the LosOS that runs and need no network. They are copied
# to /usr, which Danube's sandbox shows, and again when an update brought
# others.
set -eu

disc=/run/losos-handbook
pages=/usr/local/share/doc/losos-handbook

# One at a time, as a second press on the entry may come while the first copies.
exec 9>/run/losos-handbook.lock
flock 9

mkdir -p "$disc"
mount -o ro -L cidata "$disc"
trap 'umount "$disc"' EXIT
if ! cmp -s "$disc/handbook/version" "$pages/version"; then
  rm -rf "$pages"
  mkdir -p "$pages"
  # The version last: pages without it are copied again.
  cp -r "$disc/handbook/site" "$disc/handbook/losos-handbook.desktop" "$pages/"
  cp "$disc/handbook/version" "$pages/"
fi

# An entry that only this knows: the search on the host has its own.
LOSOS_GUEST_APPLICATIONS=$pages losos-guest-run losos-handbook
