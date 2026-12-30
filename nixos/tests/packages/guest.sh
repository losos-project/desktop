# A stand-in for the other systems, under the name of each one's command. It
# is as the file `state-NAME` says, and writes down what it is told, with what
# a file holds.
desk=$HOME/desk
name=${0##*/}
name=${name%-app-support}
case ${1:-} in
  status) cat "$desk/state-$name" 2> /dev/null || echo '{"state":"off"}' ;;
  setup | start) echo '{"state":"running"}' > "$desk/state-$name" ;;
esac
[ "${1:-}" = status ] || echo "$name $*" >> "$desk/told"
file=${!#}
[ ! -f "$file" ] || cp "$file" "$desk/given"
