# Opens an app inside the machine, on a small desktop of its own with nothing
# of LosOS's between them (docs/linux-app-trial.md). app-trial puts this
# there, and `order` with the app's entry and the desktop's programs.
cd "$(dirname "$0")" || exit
rm -rf out
mkdir out
. ./order

# What the app printed when LosOS opened it.
sudo -n journalctl --unit losos-apps --output cat --lines 40 --no-pager > out/journal 2>&1

for folder in "$HOME/.local/share" $(echo "$XDG_DATA_DIRS" | tr : ' '); do
  entry=$folder/applications/$app.desktop
  [ ! -e "$entry" ] || break
done
program=$(sed -n '/^\[Desktop Entry\]/,/^\[Desktop Action/s/^Exec *= *//p' "$entry" |
  head -n 1 | sed 's/ *%[a-zA-Z]//g; s/%%/%/g')
echo "exec $program" > start

unset WAYLAND_DISPLAY DISPLAY GSK_RENDERER
export PATH="$PATH:$kit/bin" XDG_CURRENT_DESKTOP=sway XDG_SESSION_TYPE=wayland
exec dbus-run-session --config-file "$kit/dbus-1/session.conf" -- \
  ./app-trial session "$PWD/out" sh "$PWD/start"
