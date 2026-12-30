# losos-flatpak-leave-machine: brings what is in the Flatpak machine, where
# every Flatpak app ran before each had a machine of its own, to the host
# (docs/app-machines.md, "From the Flatpak machine").
#
# The apps are installed again from Flathub rather than copied: their
# launchers would run on the host, and nothing a machine says is trusted that
# far. Their data and the machine's home folder come over as a tar archive,
# which flatpak-leave-archive.sh gets out of it.
#
# Without Flathub the machine is left as it is. An app that could not be
# installed all the same, as when the network went away half way, is written
# down and tried again at every later sign-in, also once the machine is gone.
#
# Nothing is deleted. What the host already has for an app moves aside, and
# the machine is removed while its disk stays among the machines' disks.
# Exit status 75 (EX_TEMPFAIL) says to try again later.

machine=flatpak
definition=${LOSOS_MACHINES:-/var/lib/losos-machine-definitions}/$machine/machine.xml
running=/run/losos-machines/$machine.xml
state=${XDG_STATE_HOME:-$HOME/.local/state}/losos
apps=$HOME/.var/app
overrides=${XDG_DATA_HOME:-$HOME/.local/share}/flatpak/overrides
# One ID a line: the apps to try again, and those Flathub no longer has.
again=$state/flatpak-not-installed
gone=$state/flatpak-not-on-flathub

# Every app Flathub has, or nothing. A person who disabled Flathub is not
# waited for: nothing can be installed until they say otherwise.
catalogue=
flathub_on() { flatpak remotes --system --columns=name | grep -qx flathub; }
flathub_answers() {
  local try
  for try in 1 2 3 4; do
    # At a sign-in right after the start, the network may be a moment behind.
    [ "$try" = 1 ] || sleep 15
    # On a network that never answers, flatpak would wait for six minutes.
    if catalogue=$(timeout 120 flatpak remote-ls --system --app --all --columns=application flathub) &&
      [ -n "$catalogue" ]; then
      return 0
    fi
    catalogue=
  done
  echo "Flathub does not answer; the next sign-in tries again" >&2
  return 1
}

add() { grep -qxF -e "$2" "$1" 2> /dev/null || echo "$2" >> "$1"; }
drop() {
  [ -e "$again" ] || return 0
  grep -vxF -e "$1" "$again" > "$again.new" || [ $? = 1 ]
  mv "$again.new" "$again"
  [ -s "$again" ] || rm "$again"
}
# Installed, no longer to be had, or to be tried again. Only a Flathub that
# answered can say that it does not have an app.
install_app() {
  if flatpak info "$1" > /dev/null 2>&1 ||
    flatpak install --system --noninteractive -y flathub "$1"; then
    drop "$1"
  elif [ -n "$catalogue" ] && ! grep -qxF -e "$1" <<< "$catalogue"; then
    add "$gone" "$1"
    drop "$1"
  else
    add "$again" "$1"
  fi
}

later=0
if [ -s "$again" ] && flathub_on; then
  if flathub_answers; then
    mapfile -t ids < <(sort -u "$again")
    for id in "${ids[@]}"; do install_app "$id"; done
  else
    later=75
  fi
fi

[ -e "$definition" ] || exit "$later"
# One a person made themselves under this name is not the OS's.
grep -qE "template name=['\"]losos-flatpak['\"]" "$definition" || exit "$later"
if [ -z "$catalogue" ] && flathub_on; then
  flathub_answers || exit 75
fi
# Last, because the wait above is long enough to start the machine in.
if [ -e "$running" ]; then
  echo "the $machine machine is running; its apps move once it is off" >&2
  exit 75
fi

mkdir -p "$state" "$apps"
work=$(mktemp -d "$apps/.leaving.XXXXXX")
trap 'rm -rf "$work"' EXIT

losos-flatpak-leave-archive "$machine" "$work/archive"

mkdir "$work/home"
tar --extract --file="$work/archive" --directory="$work/home" --no-same-owner --no-same-permissions
rm "$work/archive"

# An ID is a name of letters, digits, dots, dashes and underscores.
list=$work/home/.losos-apps
[ -f "$list" ] && [ ! -L "$list" ]
mapfile -t ids < <(grep -xE '[A-Za-z_][A-Za-z0-9_-]*(\.[A-Za-z_][A-Za-z0-9_-]*)+' "$list" | sort -u)
for id in "${ids[@]}"; do
  install_app "$id"
  # What its owner let it do or kept it from, unless they have said since.
  rules=$work/home/.local/share/flatpak/overrides/$id
  if [ ! -e "$overrides/$id" ] && [ -f "$rules" ] && [ "$(realpath "$rules")" = "$(realpath "$work")/home/.local/share/flatpak/overrides/$id" ]; then
    mkdir -p "$overrides"
    cp "$rules" "$overrides/$id"
  fi
  # A folder and nothing else: a link would lead the app somewhere of the
  # person's.
  data=$work/home/.var/app/$id
  if [ -L "$work/home/.var" ] || [ -L "$work/home/.var/app" ] || [ -L "$data" ] || [ ! -d "$data" ]; then
    continue
  fi
  if [ -e "$apps/$id" ]; then
    mkdir -p "$apps.before"
    mv --no-target-directory --backup=numbered "$apps/$id" "$apps.before/$id"
  fi
  mv --no-target-directory "$data" "$apps/$id"
done
rm -rf "$work/home/.var" "$list" "$work/home/.local" "$work/home/.config"

# What the person kept in the machine's home folder, if anything.
find "$work/home" -depth -type d -empty -delete
if [ -d "$work/home" ]; then
  mv --no-target-directory --backup=numbered "$work/home" "$HOME/From the Flatpak machine"
fi

busctl call org.losos.Machines /org/losos/Machines org.losos.Machines Remove s "$machine"
echo "the $machine machine's apps are on the host; its disk is still in /var/lib/libvirt/images"
