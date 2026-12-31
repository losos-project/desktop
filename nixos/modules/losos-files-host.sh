# The host's half of the files machine (files-machine.nix): mounts each
# volume @machine@ lists under /run/media/<user>/<name> for the person
# whose session is in front, with sshfs reading SFTP from the machine over
# losos-vm-call, and lets go of each one that goes. Runs while the machine
# does; its unit stops with it, and everything it mounted goes then.

state=@state@
mkdir -p "$state/mounts"

# The user of the session in front, if there is one.
active_user() {
  local session
  session=$(loginctl show-seat seat0 -p ActiveSession --value 2>/dev/null) || return 1
  [ -n "$session" ] || return 1
  loginctl show-session "$session" -p Name --value 2>/dev/null
}

# Whether the machine's name for a volume is one single, visible path
# component. The machine is untrusted, so a name with a slash, a leading dot
# or a control character (../../etc, say) is never used to build a path.
valid_name() {
  local name=$1
  [ -n "$name" ] && [ "${#name}" -le 255 ] || return 1
  case $name in
    .* | */*) return 1 ;;
  esac
  [[ $name != *[[:cntrl:]]* ]]
}

# A mount is an sshfs whose "ssh" is losos-vm-call (@sftp@ runs it with
# the volume's name), kept by its pid in $state/mounts/<name>, which also
# holds where it is mounted.
mount_one() {
  local name=$1 user=$2 uid gid dir
  if ! valid_name "$name"; then
    echo "$name: not a name to mount, skipped" >&2
    return 0
  fi
  uid=$(id -u "$user")
  gid=$(id -g "$user")
  dir=/run/media/$user/$name
  # Root's, for the person to go through and not to change: sshfs mounts by
  # path as root, so nobody else may put another folder or a link there.
  install -d -m 0750 -o root -g "$gid" "/run/media/$user"
  # The group is for the portal machine, which sees no ACL. Here it opens
  # nothing: every account may have the same one.
  setfacl --set "u::rwx,u:$uid:r-x,g::---,m::r-x,o::---" "/run/media/$user"
  if [ -L "$dir" ] || { [ ! -d "$dir" ] && ! mkdir "$dir"; }; then
    echo "$name: cannot make $dir, skipped" >&2
    return 0
  fi
  # The files are the person's: sshfs shows them as theirs and lets the
  # kernel check access as it would for their own.
  LOSOS_FILES_NAME=$name setsid sshfs -f \
    -o ssh_command=@sftp@,allow_other,default_permissions,noexec \
    -o "uid=$uid,gid=$gid,fsname=@machine@,subtype=losos-files" \
    "files:/media/$name" "$dir" &
  printf '%s\n%s\n' "$!" "$dir" > "$state/mounts/$name"
  echo "$name: mounted for $user at $dir"
}

unmount_one() {
  local name=$1 pid dir
  { read -r pid; read -r dir; } < "$state/mounts/$name" || true
  [ -n "${dir:-}" ] && fusermount3 -uz "$dir" 2>/dev/null || true
  [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null || true
  [ -n "${dir:-}" ] && rmdir "$dir" 2>/dev/null || true
  rm -f "$state/mounts/$name"
  echo "$name: let go"
}

cleanup() {
  # An `if`: with nothing mounted, a failed test would be this function's
  # result and end the script, which calls it as soon as someone logs in.
  for file in "$state"/mounts/*; do
    if [ -e "$file" ]; then unmount_one "$(basename "$file")"; fi
  done
  show_unnamed ""
}
trap cleanup EXIT

# Files looks at the drives again when a file here comes or goes: one for each
# volume in the list $1 that has no name, such as an encrypted stick. The
# machine is untrusted, so only a plain word is ever a file's name.
show_unnamed() {
  local dir=@unnamed@ device file
  [ -n "$dir" ] || return 0
  local -A there=()
  while IFS= read -r device; do
    if [[ $device =~ ^[a-z0-9]{1,16}$ ]]; then there[$device]=1; fi
  done < <(printf '%s\n' "$1" | sed -n 's/^\t[^\t]*\t[^\t]*\t\([^\t]*\)\t.*/\1/p')
  for file in "$dir"/stick-*; do
    [ -e "$file" ] || continue
    [ -n "${there[${file##*/stick-}]:-}" ] || rm -f "$file"
  done
  for device in "${!there[@]}"; do
    [ -e "$dir/stick-$device" ] || : > "$dir/stick-$device"
  done
}
trap 'exit 0' TERM INT

user=
while :; do
  now=$(active_user || true)
  # Another person in front: theirs, not the last one's.
  if [ "$now" != "$user" ]; then
    cleanup
    # What the last one opened with an administrator's password is closed.
    if [ -n "$user" ]; then @leave@; fi
    user=$now
  fi
  if [ -n "$user" ] && list=$(losos-vm-call call @list@ 2>/dev/null); then
    show_unnamed "$list"
    names=$(printf '%s\n' "$list" | cut -f1 | while IFS= read -r candidate; do
      if valid_name "$candidate"; then printf '%s\n' "$candidate"; fi
    done)
    for file in "$state"/mounts/*; do
      [ -e "$file" ] || continue
      name=$(basename "$file")
      pid=$(head -n1 "$file")
      # Gone from the machine, or its connection ended (ejected, or the
      # sftp-server died): let go, and mount it again if it is still there.
      if ! printf '%s\n' "$names" | grep -qxF -- "$name" || ! kill -0 "$pid" 2>/dev/null; then
        unmount_one "$name"
      fi
    done
    while IFS= read -r name; do
      [ -n "$name" ] || continue
      [ -e "$state/mounts/$name" ] || mount_one "$name" "$user"
    done <<< "$names"
  fi
  sleep 2
done
