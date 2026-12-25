# losos-shares list|add|remove|eject: the network shares, for Settings and a
# terminal (shares-machine.nix, docs/files-machine.md). Adding starts the
# network shares machine, which only an administrator may, so it goes through
# losos-system.

usage() {
  echo "usage: losos-shares list" >&2
  echo "       losos-shares add <name> <smb://|nfs://|davs://...> (user and password on stdin, one per line, or asked for in a terminal)" >&2
  echo "       losos-shares remove|eject <name>" >&2
  exit 2
}

# Without this command's input, which is the share's user and password and
# would be gone before shares-add reads it.
answers() {
  losos-vm-call call shares-list < /dev/null > /dev/null 2>&1
}

case ${1:-} in
  list) exec losos-vm-call call shares-list ;;
  add)
    [ $# -eq 3 ] || usage
    # A machine that runs already needs nobody's password.
    if ! answers; then
      losos-system start losos-shares-wanted.service
      for _ in $(seq 120); do
        answers && break
        sleep 1
      done
    fi
    # losos-vm-call never forwards what is typed, so it is read here. NFS
    # and guest shares have no user.
    if [ -t 0 ]; then
      read -rp "User (empty for none): " user
      password=""
      if [ -n "$user" ]; then
        read -rsp "Password: " password
        echo >&2
      fi
      printf '%s\n%s\n' "$user" "$password" | losos-vm-call call shares-add "$2" "$3"
    else
      exec losos-vm-call call shares-add "$2" "$3"
    fi
    ;;
  remove) [ $# -eq 2 ] || usage; exec losos-vm-call call shares-remove "$2" ;;
  eject) [ $# -eq 2 ] || usage; exec losos-vm-call call shares-eject "$2" ;;
  *) usage ;;
esac
