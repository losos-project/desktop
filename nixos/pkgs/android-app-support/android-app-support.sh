# android-app-support: a person's own Pixel, a virtual one, and its apps
# as windows of their own on the desktop (docs/android-apps.md).
#
#   android-app-support status          what it is doing, as one line of JSON
#   android-app-support setup           download Android and make the Pixel
#   android-app-support start | stop    start the Pixel, or stop it
#   android-app-support run PACKAGE     open an app in a window of its own
#   android-app-support phone           the whole phone's screen in a window
#   android-app-support install APK...  install apps from APK files
#   android-app-support install --together APK...
#                                       install one app that is in parts
#   android-app-support install --open APK...
#                                       install apps and open them
#   android-app-support open-url URL    open an address in a window
#   android-app-support device          what the Pixel is, for Google Play
#   android-app-support files           the phone's files, as SFTP on standard
#                                       input and output (docs/router.md)
#   android-app-support sync            list the apps again, with icons
#   android-app-support gpu [PACKAGE]   what the Pixel draws with, and how
#                                       fast an app's frames came
#
# and, for the user units in modules/android-apps.nix: `emulator`, the
# Pixel itself, `shutdown`, its clean stop, `watch`, which keeps the app
# list current while it runs, and `adb-server`, adb's server.
#
# What each part does is in a file of its own beside this one, which script.nix
# puts in front of it. @emulatorUrl@ and the rest are filled in there.

data=${XDG_DATA_HOME:-$HOME/.local/share}/android-app-support
state=${XDG_STATE_HOME:-$HOME/.local/state}/android-app-support
sdk=$data/sdk
avd=$data/avd
# There from the setup until the Pixel has let this computer in once.
new=$avd/pixel.avd/new
system_image=system-images/@imageDir@
# A Pixel keeps the image it was made with when that is the earlier one: its
# storage was written with 16 KB pages, which the new one has not.
earlier_image=system-images/@earlierImageDir@
if [ -e "$sdk/$earlier_image/system.img" ]; then system_image=$earlier_image; fi
mkdir -p "$data" "$state"

# The emulator and adb read these: the SDK the Pixel runs from, the
# Pixel's own files, and the adb keys and console token, which are the
# person's and stay in their data.
export ANDROID_SDK_ROOT=$sdk ANDROID_HOME=$sdk ANDROID_AVD_HOME=$avd
export ANDROID_USER_HOME=$data/user ANDROID_EMULATOR_HOME=$data/user
mkdir -p "$ANDROID_USER_HOME"

# The key adb signs in to the Pixel with. A Play image lets adb in only
# with a key the emulator gave it as Android booted, read from adbkey.pub
# here, so the key is made before anything starts the emulator or adb's
# server: when adb's server made it first, as it does when it finds none,
# a Pixel that booted meanwhile said "device unauthorized" to every
# command. ADB_VENDOR_KEYS makes the server offer this key whichever
# directory it keeps its own in. The lock stops two commands started at
# once from each writing half a pair.
adbkey=$ANDROID_USER_HOME/adbkey
if [ ! -s "$adbkey.pub" ]; then
  (
    flock 9
    [ -s "$adbkey.pub" ] || adb keygen "$adbkey" > /dev/null 2>&1
  ) 9> "$ANDROID_USER_HOME/adbkey.lock"
fi
export ADB_VENDOR_KEYS=$adbkey

# adb's server on a socket in the person's runtime directory, which only
# they can open. Its default, TCP port 5037 on localhost, is one server for
# everyone on the computer, so another person's adb would reach this
# person's Pixel through it, with this person's key.
export ADB_SERVER_SOCKET=localfilesystem:${XDG_RUNTIME_DIR:?no XDG_RUNTIME_DIR}/android-app-support-adb

# The server runs as a unit of its own, android-app-support-adb, started
# here before any adb command can start it. An adb command that finds no
# server forks one, which then lives in the cgroup of whatever ran that
# command: started from the setup, it died as the setup's unit finished,
# and the install after it lost its connection halfway; started inside the
# sync's lock, it kept the lock's file open and every later sync waited
# for it forever.
# The unit is up once its process is, a moment before the socket is, so
# the wait for the socket keeps the next command from forking a server.
cmd_adb_server() { exec adb nodaemon server; }
if [ "${1:-}" != adb-server ]; then
  systemctl --user start android-app-support-adb.service 2> /dev/null || true
  for _ in $(seq 50); do
    [ -S "${ADB_SERVER_SOCKET#localfilesystem:}" ] && break
    sleep 0.1
  done
fi

# The Pixel's console port, and its adb port one above. Each person's
# Pixel has its own pair, from their UID, among the sixteen pairs adb
# looks for emulators on (5554 to 5585). adb on the Pixel still asks for
# this person's key, so a port another person can see is no way in.
port=$((5554 + 2 * ($(id -u) % 16)))
serial=emulator-$port

say() { printf '%s\n' "$*" >&2; }

# What the setup is doing, in words, and its percentage, for `status`.
progress() { printf '%s\n' "$@" > "$state/setup.new" && mv "$state/setup.new" "$state/setup"; }

json() {
  jq -cn --arg state "$1" --arg detail "${2:-}" --arg serial "$serial" \
    '($detail / "\n") as [$words, $percent] | {state: $state, detail: ($words // ""), percent: ($percent // "null" | fromjson), serial: $serial}'
}

set_up() { [ -e "$avd/pixel.ini" ] && [ -e "$sdk/$system_image/system.img" ]; }

active() { systemctl --user -q is-active "$1"; }

cmd_status() {
  if [ "$(uname -m)" != x86_64 ] || [ ! -e /dev/kvm ]; then
    json unsupported "This computer cannot run virtual machines: Android app support needs an x86-64 processor with virtualisation turned on."
  elif active android-app-support-setup.service; then
    json setting-up "$(cat "$state/setup" 2> /dev/null || echo "Starting")"
  elif systemctl --user -q is-failed android-app-support-setup.service; then
    json failed "$(cat "$state/setup" 2> /dev/null || echo "The setup stopped")"
  elif ! set_up; then
    json new
  elif ! active android-app-support.service; then
    json off
  elif booted; then
    json running
  else
    json starting "Android is starting"
  fi
}

cmd_start() {
  if ! set_up; then
    systemctl --user start --no-block android-app-support-setup.service
    say "Android is being set up; its apps open once it is ready."
    exit 1
  fi
  systemctl --user start android-app-support.service
  wait_booted 300 || { say "android-app-support: the Pixel did not start"; exit 1; }
  # Its screen stays on: a phone whose screen goes off stops drawing the
  # apps on its other displays too. And it keeps this computer's key, which
  # Android would forget after a week in which no app was opened.
  adb -s "$serial" shell 'svc power stayon true; settings put system screen_off_timeout 2147483647
    settings put global adb_allowed_connection_time 0' > /dev/null 2>&1 || true
}

cmd_stop() {
  systemctl --user stop android-app-support.service
}

# The Pixel is in use for as long as one of these runs, and otherwise stops
# after five minutes (docs/guest-sleep.md).
case ${1:-} in
  run | phone | install | open-url | gpu)
    [ -n "${ANDROID_APP_SUPPORT_HELD:-}" ] ||
      ANDROID_APP_SUPPORT_HELD=1 exec losos-guest-sleep using android "$0" "$@"
    ;;
esac

command=${1:-status}
shift || true
case $command in
  status | setup | start | stop | run | phone | install | open-url | link | device | files | sync | gpu | emulator | shutdown | watch | adb-server)
    "cmd_${command//-/_}" "$@"
    ;;
  *)
    say "usage: android-app-support status|setup|start|stop|run PACKAGE|phone|install [--together] [--open] APK...|open-url URL|device|files|sync|gpu [PACKAGE]"
    exit 2
    ;;
esac
