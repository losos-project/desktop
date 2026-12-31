# A stand-in for another system, under the name of its command. Its files are
# this machine's own, and its person's home is /srv/NAME/home. Its app adds a
# line to the file it is given, as a person who saves it would.
name=${0##*/}
name=${name%-app-support}
desk=$HOME/desk
echo "$name $*" >> "$desk/told"
case ${1:-} in
  status) echo '{"state":"running"}' ;;
  files) HOME=/srv/$name/home exec "$serve" ;;
  open)
    [ -f "$3" ] || exit 0
    sleep 3
    echo "added in $name" > "$3.new"
    cat "$3" "$3.new" > "$3.whole"
    mv "$3.whole" "$3"
    rm "$3.new"
    sleep 3
    ;;
esac
