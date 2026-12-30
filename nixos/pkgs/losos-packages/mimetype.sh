# What xdg-mime, and so xdg-open, asks for a file's type when it is there. By
# itself xdg-mime asks `file`, which takes a Windows app package and a Mac app
# for any other zip, and a disk image for whatever it starts with.
#
#   mimetype --brief --dereference FILE
[ "${1:-}" != --version ] || { echo "mimetype, of losos-packages"; exit; }
file=${!#}
if [ -f "$file" ] && losos-packages type "$file" 2> /dev/null; then exit; fi
exec file --brief --dereference --mime-type -- "$file"
