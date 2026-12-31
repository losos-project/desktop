# The Pixel's apps: listed as desktop entries on the desktop, kept current
# while it runs, and installed from APK files.

# The apps, as desktop entries for the app grid and a list for the Android
# app support app: each launchable app's package, name and icon, read on
# the Pixel by Apps (java/org/losos/android/Apps.java) as its launcher
# reads them. The app grid gets the apps the person installed, and Google
# Play to install more; the apps the phone came with (Settings, Contacts,
# Chrome) are on Compatibility's Android page, so the grid has one Settings.
#
# One at a time: the setup, an install and the watcher below each list the
# apps, and two at once wrote over each other's files, here and on the
# Pixel.
#
# Up to three times: adbd on the Pixel restarts once more after a first
# boot says it has finished, and adb's server then forgets the Pixel (it
# hears of an emulator only from register), so a listing begun just before
# lost the Pixel halfway with "device offline" or "not found" and failed
# the setup. wait_booted tells the server about the Pixel again.
# The listing runs in the background and is waited for: run as the test
# of an `if`, its first failed command would not have stopped it.
cmd_sync() {
  mkdir -p "$data"
  local attempt
  for attempt in 1 2 3; do
    (
      flock -w 600 9 || { say "android-app-support: another listing of the apps did not finish"; exit 1; }
      sync_apps
    ) 9> "$data/sync.lock" &
    if wait $!; then return 0; fi
    [ "$attempt" -lt 3 ] && wait_booted 300 || return 1
  done
}

sync_apps() {
  local apps=$data/apps.tsv icons=$data/icons remote=/data/local/tmp/losos-apps
  local applications=${XDG_DATA_HOME:-$HOME/.local/share}/applications
  adb -s "$serial" push @appsDex@ "$remote.dex" > /dev/null
  run_apps() { adb -s "$serial" shell CLASSPATH="$remote.dex" app_process / org.losos.android.Apps "$@"; }
  run_apps list | tr -d '\r' | LC_ALL=C sort -u > "$apps.new"
  [ -s "$apps.new" ] || { rm -f "$apps.new"; say "android-app-support: the Pixel listed no apps"; return 1; }
  run_apps icons "$remote-icons" 192 > /dev/null
  rm -rf "$icons.new"
  mkdir -p "$icons.new"
  adb -s "$serial" pull "$remote-icons/." "$icons.new" > /dev/null
  adb -s "$serial" shell rm -rf "$remote-icons" > /dev/null
  rm -rf "$icons"
  mv "$icons.new" "$icons"
  mv "$apps.new" "$apps"

  mkdir -p "$applications"
  # Entries this wrote before, which the list below replaces: an app the
  # person removed from the Pixel leaves the app grid with it.
  grep -l '^X-Android-App-Support=true' "$applications"/android-*.desktop 2> /dev/null | xargs -r rm -f || true
  while IFS=$'\t' read -r package name origin; do
    [ "$origin" = user ] || [ "$package" = com.android.vending ] || continue
    icon=$icons/$package.png
    [ -e "$icon" ] || icon=phone
    cat > "$applications/android-$package.desktop" << EOF
[Desktop Entry]
Type=Application
Name=$name
Comment=Android app
Exec=android-app-support run $package
Icon=$icon
Categories=Android;
Keywords=android;
StartupWMClass=android.$package
X-Android-Package=$package
X-Android-App-Support=true
EOF
  done < "$apps"
}

# Lists the apps again whenever the Pixel's packages change, which is how an
# app installed from Google Play reaches the app grid. Run by the user unit
# android-app-support-apps.service while the Pixel runs.
cmd_watch() {
  wait_booted 900 || exit 0
  adb -s "$serial" shell 'svc power stayon true; settings put system screen_off_timeout 2147483647' > /dev/null 2>&1 || true
  local last='' now
  while active android-app-support.service; do
    # adb's server forgets a Pixel whose adbd restarted; this finds it again.
    register
    reconnect_stuck
    now=$(adb -s "$serial" shell pm list packages -3 2> /dev/null | LC_ALL=C sort | sha256sum) || now=
    if [ -n "$now" ] && [ "$now" != "$last" ]; then
      cmd_sync && last=$now
    fi
    sleep 10
  done
}

name_of() {
  awk -F '\t' -v p="$1" '$1 == p { print $2; exit }' "$data/apps.tsv" 2> /dev/null
}

# Where each app's files are, which changes with every install of it.
packages() {
  adb -s "$serial" shell pm list packages -f | tr -d '\r' | LC_ALL=C sort
}

# Android takes an APK's code for the PC's processor where there is any, but
# some have only a part of it for that and all of it for ARM. Such an app
# would not find the rest, so it is installed as one for ARM, which the Pixel
# translates. Prints adb's options for it.
abi_of() {
  { unzip -Z1 "$1" 'lib/*' 2> /dev/null || true; } | awk -F / '
    $2 == "x86_64" { pc[$3] = has = 1 }
    $2 == "arm64-v8a" { arm[$3] = 1 }
    END { for (code in arm) if (has && !(code in pc)) { print "--abi arm64-v8a"; exit } }'
}

# With --together the files are one app, in the parts Google Play hands out.
# With --open the apps open once they are installed, each in a unit of its
# own: the caller does not wait for their windows to close.
cmd_install() {
  local together='' open='' before=''
  while :; do
    case ${1:-} in
      --together) together=1 ;;
      --open) open=1 ;;
      *) break ;;
    esac
    shift
  done
  [ $# -gt 0 ] || { say "usage: android-app-support install [--together] [--open] APK..."; exit 2; }
  cmd_start
  [ -z "$open" ] || before=$(packages)
  if [ -n "$together" ]; then
    adb -s "$serial" install-multiple -r "$@" || { say "android-app-support: the app did not install"; exit 1; }
  else
    local apk abi
    for apk in "$@"; do
      read -ra abi <<< "$(abi_of "$apk")"
      adb -s "$serial" install -r "${abi[@]}" "$apk" || { say "android-app-support: $apk did not install"; exit 1; }
    done
  fi
  cmd_sync
  [ -z "$open" ] || open_new "$before"
}

# Opens the apps that are not where the list says. One without a screen of
# its own, such as a keyboard, has nothing to open.
open_new() {
  local package
  while IFS= read -r package; do
    package=${package##*=}
    [ -n "$(name_of "$package")" ] || continue
    systemd-run --user --quiet --collect --slice=app.slice -- "$0" run "$package"
  done < <(LC_ALL=C comm -13 <(printf '%s\n' "$1") <(packages))
}
