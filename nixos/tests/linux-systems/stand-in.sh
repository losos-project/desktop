# What linux-systems starts, under each one's name (../linux-systems.nix).
set -eu
name=${0##*/}
echo "$name $*" >> "$HOME/told"

# The word after OPTION.
after() {
  local option=$1
  shift
  while [ "$1" != "$option" ]; do shift; done
  echo "$2"
}

case $name in
  curl)
    # A line that breaks after 100 MB each time. The file is all holes.
    range=$(after --range "$@")
    first=${range%-*} last=${range#*-}
    length=$((last - first + 1 > 100000000 ? 100000000 : last - first + 1))
    truncate --size "+$length" /dev/stdout
    [ "$((first + length))" -gt "$last" ] || exit 56
    ;;
  df) printf 'Avail\n%s\n' "$(cat "$HOME/free")" ;;
  sha256sum) cat "$HOME/sum" ;;
  losos-draws-with-card) [ -e "$HOME/card" ] ;;
  virtiofsd | vhost-device-vsock)
    # The real one says whether it would take these options.
    "$HELPERS/$name" "$@" --help > /dev/null
    # The end that QEMU looks for, and the one where the app server is.
    if [ "$name" = virtiofsd ]; then
      exec socat UNIX-LISTEN:"$(after --socket-path "$@")" /dev/null
    fi
    socat UNIX-LISTEN:"$(after --socket "$@")" /dev/null &
    exec socat UNIX-LISTEN:"$(after --uds-path "$@")",fork SYSTEM:'read -r; echo OK 1024; sleep 1'
    ;;
  qemu-system-x86_64)
    while ! [ -e "$HOME/off" ]; do sleep 0.1; done
    ;;
  systemctl)
    unit=${!#}
    pid=$(cat "$HOME/$unit" 2> /dev/null || true)
    key=${unit#*@}
    verb=run
    [ "${unit%@*}" = linux-system ] || verb=prepare
    alive() { [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; }
    case " $* " in
      *" show "*) if alive; then echo active; else echo inactive; fi ;;
      *" is-active "*) alive ;;
      *" start "*)
        rm -f "$HOME/off"
        setsid "$PROGRAM" "${key%.service}" $verb > "$HOME/$unit.log" 2>&1 < /dev/null &
        echo $! > "$HOME/$unit"
        ;;
      *" stop "*)
        touch "$HOME/off"
        while alive; do sleep 0.1; done
        ;;
    esac
    ;;
esac
