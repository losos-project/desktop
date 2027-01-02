# The command `danube`: the browser from the terminal, for derisk's web page
# wallpaper and for the handbook. The browser is a Flatpak (danube-flatpak.nix),
# and its sandbox gets the files it is told to open.
id=org.losos.Danube

if [ -z "$(flatpak list --app --columns=application | grep -xF "$id")" ]; then
  say="It is downloaded once this computer has an internet connection."
  echo "Danube is not installed yet. $say" >&2
  notify-send --icon=web-browser -- "Danube is not installed yet" "$say" || true
  exit 1
fi

# A page's folder is for this run alone: the files beside a wallpaper's page
# belong to it. Elsewhere Danube may run already, and the document portal hands
# it the one file.
folder() {
  local path
  path=$(printf '%b' "${1//%/\\x}")
  dirname "$path"
}

options=(--file-forwarding)
words=()
for word in "$@"; do
  if [[ $word == file://* && ${1-} == --background ]]; then
    options+=("--filesystem=$(folder "${word#file://}"):ro")
    words+=("$word")
  elif [[ $word == file://* ]]; then
    words+=(@@u "$word" @@)
  elif [ -e "$word" ]; then
    # An extension to install, which can be a folder.
    word=$(realpath "$word")
    options+=("--filesystem=$word:ro")
    words+=("$word")
  else
    words+=("$word")
  fi
done
exec flatpak run "${options[@]}" "$id" "${words[@]}"
