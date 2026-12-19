# losos-guest-run: what the host's desktop asks of this guest, through the
# QEMU guest agent (derisk-machines' guest module holds the other half).
#
#   losos-guest-run --list   one line per app the desktop can open here:
#                            its desktop file ID, a tab, and its name
#   losos-guest-run <id>     start that app as the guest's user and return
#   losos-guest-run --wait [--private <disk>] <id>
#                            the same, but return when the app has ended, with
#                            its exit status, and, with --private, first mount
#                            that disk (made into an ext4 file system when it
#                            is blank) as the app's own data folder,
#                            ~/.var/app/<id>. flatkvm's machine for one app
#                            runs it so: the machine ends with the app, and the
#                            disk is what outlives it.
#
# The agent runs this as root, with an environment of its own; the app runs
# in the user's systemd manager instead, with WAYLAND_DISPLAY pointing at the
# guest's waypipe server, so its windows go to the host's desktop.
#
# The same script runs in the LosOS guest template and, from the Linux tools
# CD, in other distributions (nixos/guest-tools/linux/); what differs between
# them is substituted in: the user, and the waypipe server's socket.

user=@user@
display=@display@

wait=()
private=
while [ $# -gt 0 ]; do
  case $1 in
    --wait)
      wait=(--wait)
      shift
      ;;
    --private)
      [ $# -ge 2 ] || {
        echo "--private needs a disk" >&2
        exit 2
      }
      private=$2
      shift 2
      ;;
    *) break ;;
  esac
done

# Where desktop files are, the user's own first, as XDG orders them: an ID
# found earlier hides the same ID further down.
dirs=(
  "/home/$user/.local/share/applications"
  "/home/$user/.local/share/flatpak/exports/share/applications"
  /var/lib/flatpak/exports/share/applications
  /run/current-system/sw/share/applications
  /usr/local/share/applications
  /usr/share/applications
)

# A build lists a template's apps before it ever boots (machines.nix,
# <name>.apps): it names the directories to read instead.
if [ -n "${LOSOS_GUEST_APPLICATIONS-}" ]; then
  IFS=: read -ra dirs <<<"$LOSOS_GUEST_APPLICATIONS"
fi

# The [Desktop Entry] group's value for `key`, unlocalised, from `file`.
entry() {
  awk -F= -v key="$2" '
    /^\[/ { group = $0; next }
    group == "[Desktop Entry]" && $1 == key { sub(/^[^=]*=/, ""); print; exit }
  ' "$1"
}

# Whether `file` is an app a person can open from the desktop: an
# application, not hidden, and not one that needs a terminal around it,
# which nothing on the host would give it.
openable() {
  [ "$(entry "$1" Type)" = Application ] &&
    [ "$(entry "$1" NoDisplay)" != true ] &&
    [ "$(entry "$1" Hidden)" != true ] &&
    [ "$(entry "$1" Terminal)" != true ] &&
    [ -n "$(entry "$1" Exec)" ]
}

if [ "${1-}" = --list ] && [ $# -eq 1 ] && [ ${#wait[@]} -eq 0 ] && [ -z "$private" ]; then
  declare -A seen
  for dir in "${dirs[@]}"; do
    [ -d "$dir" ] || continue
    for file in "$dir"/*.desktop; do
      [ -e "$file" ] || continue
      id=$(basename "$file" .desktop)
      [ -z "${seen[$id]-}" ] || continue
      seen[$id]=1
      if openable "$file"; then
        printf '%s\t%s\n' "$id" "$(entry "$file" Name)"
      fi
    done
  done
  exit 0
fi

if [ $# -ne 1 ] || [ -z "$1" ] || [[ $1 == -* ]] || [[ $1 == */* ]]; then
  echo "usage: losos-guest-run --list | losos-guest-run [--wait] [--private <disk>] <desktop file ID>" >&2
  exit 2
fi
id=${1%.desktop}

# The app's own disk, mounted where Flatpak keeps what an app stores. The
# host attaches it a moment after the machine starts, so it may not be
# there yet; a blank one is given a file system, once.
if [ -n "$private" ]; then
  for _ in $(seq 1 50); do
    [ -b "$private" ] && break
    sleep 0.2
  done
  [ -b "$private" ] || {
    echo "no disk $private here" >&2
    exit 1
  }
  blkid "$private" >/dev/null 2>&1 || mkfs.ext4 -q -L flatkvm-private "$private"
  group=$(id -gn "$user")
  # The user owns these directories, so one of them may be a link by now:
  # root creating, mounting or taking ownership through it would act on
  # whatever it points to.
  for dir in "/home/$user/.var" "/home/$user/.var/app" "/home/$user/.var/app/$id"; do
    if [ -L "$dir" ]; then
      echo "$dir is a link; not mounting the app's disk" >&2
      exit 1
    fi
    install -d -o "$user" -g "$group" "$dir"
    [ -L "$dir" ] || [ ! -d "$dir" ] && {
      echo "$dir is not a directory; not mounting the app's disk" >&2
      exit 1
    }
  done
  mountpoint -q "/home/$user/.var/app/$id" || mount "$private" "/home/$user/.var/app/$id"
  chown -h "$user:$group" "/home/$user/.var/app/$id"
fi

for dir in "${dirs[@]}"; do
  file="$dir/$id.desktop"
  [ -e "$file" ] || continue
  if ! openable "$file"; then
    echo "$id cannot be opened from the desktop" >&2
    exit 1
  fi
  # The command line without the desktop entry's field codes: nothing is
  # opened with it, so the files and URLs they stand for are empty, and
  # %i, %c and %k only ever add an icon, a name and a path.
  exec=$(entry "$file" Exec | sed -e 's/%[fFuUdDnNickvm]//g' -e 's/%%/%/g')
  # A login shell, so the app has the profile's PATH and XDG_DATA_DIRS,
  # which a unit of the user's manager does not; Exec= quotes the way the
  # shell does. The manager's own PATH has no bash, so it is named by the
  # path of the one running this. --collect, so a unit whose app failed
  # does not linger.
  exec systemd-run --quiet --collect "${wait[@]}" --user --machine="$user@.host" \
    --description="$(entry "$file" Name)" \
    --setenv=WAYLAND_DISPLAY="$display" --setenv=XDG_SESSION_TYPE=wayland \
    -- "$BASH" -lc "exec $exec"
done

echo "no app $id here" >&2
exit 1
