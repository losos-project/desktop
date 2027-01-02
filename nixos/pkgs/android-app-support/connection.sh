# The connection to the Pixel: waiting for Android to start, and getting it
# back when adb or the Pixel stops answering. script.nix puts this file in
# front of android-app-support.sh, whose variables it uses.

# Whether Android has started and apps can run. Its core can crash and start
# again by itself, and did so seconds after a first start (CI, 01-01). The
# property stays 1 meanwhile, and only the core knows the person's state.
booted() {
  [ "$(pixel_says getprop sys.boot_completed)" = 1 ] &&
    [ "$(pixel_says am get-started-user-state 0)" = RUNNING_UNLOCKED ]
}

# adb shell forwards its input, which is a caller's list of apps at times.
pixel_says() {
  adb -s "$serial" shell "$@" < /dev/null 2> /dev/null | tr -d '\r'
}

# Tells adb's server where the Pixel is. The server looks for emulators
# on their ports once, as it starts, and after that only hears of one that
# tells it on TCP port 5037, which is not where this server listens. So a
# Pixel that starts after the server is told about by hand, with the
# request the emulator would have sent: host:emulator and its adb port.
# Telling it again about a Pixel it knows does nothing.
register() {
  local request="host:emulator:$((port + 1))"
  adb start-server > /dev/null 2>&1 || return 0
  printf '%04x%s' "${#request}" "$request" |
    socat -t 2 - "UNIX-CONNECT:${ADB_SERVER_SOCKET#localfilesystem:}" 2> /dev/null || true
}

# Waits for Android to have started, for at most `seconds`. An emulator
# that died on the GPU before then is started once more on SwiftShader
# (cmd_emulator); one that was stopped, or died on SwiftShader, is not.
# $state/booted says that Android has started since the emulator did, and
# its time is when Android was last heard of. One that then answers nothing
# for four minutes is frozen, and is started again twice at most. So is a new
# one that refuses this computer's key for a minute (cmd_emulator).
wait_booted() {
  local seconds=$1 start=$SECONDS retried='' last_seen=unset since=$SECONDS restarts=0
  while [ $((SECONDS - start)) -lt "$seconds" ]; do
    if ! active android-app-support.service; then
      # Another command is starting it again (restart_frozen).
      if [ -e "$state/frozen" ]; then sleep 1; continue; fi
      [ -z "$retried" ] || return 1
      [ "$(systemctl --user show -P Result android-app-support.service)" != success ] || return 1
      [ "$(cat "$state/gpu" 2> /dev/null)" = host ] || return 1
      retried=1
      say "android-app-support: the Pixel stopped on the GPU before it started; starting it with SwiftShader"
      touch "$state/swiftshader"
      systemctl --user reset-failed android-app-support.service 2> /dev/null || true
      systemctl --user start android-app-support.service || return 1
      continue
    fi
    register
    if booted; then
      touch "$state/booted"
      rm -f "$new" "$state/resumed"
      return 0
    fi
    if [ "$restarts" -lt 2 ] && { refused || { [ $((SECONDS - start)) -ge 240 ] && silent 240; }; }; then
      restarts=$((restarts + 1))
      restart_frozen || return 1
      # Android starts from nothing again, which takes as long as it did.
      seconds=1800 start=$SECONDS
      continue
    fi
    reconnect_stuck
    sleep 2
  done
  return 1
}

# Passes on what the emulator prints, and notes when it says that Android has
# started, or goes on from a snapshot. adb can lose the Pixel within seconds
# of that, before it has answered even once (CI, 12-23), so booted alone would
# miss the start.
note_boot() {
  local line
  while IFS= read -r line; do
    printf '%s\n' "$line"
    case $line in
      *'Boot completed in'*) touch "$state/booted" ;;
      *'Successfully loaded snapshot'*) touch "$state/booted" "$state/resumed" ;;
    esac
  done
}

# Whether Android has started and was last heard of `seconds` ago or more.
silent() {
  local heard
  heard=$(stat -c %Y "$state/booted" 2> /dev/null) || return 1
  [ $(($(date +%s) - heard)) -ge "$1" ]
}

# Whether a new Pixel has started and does not take this computer's key.
refused() {
  [ -e "$new" ] && [ "${last_seen-}" = unauthorized ] && silent 60
}

# Starts the Pixel again after it froze, which leaves new connections
# unanswered too (CI, 12-22 and 12-23: up to a minute after the first boot,
# and for the hour the test still waited). $state/frozen has its stop kill it
# (cmd_shutdown), as a clean one would save the frozen Pixel as the snapshot
# the next start resumes.
#
# Stop and start are one job of systemd's. The unit that lists the apps ends
# with the Pixel, so when it did both itself, it ended in between, and
# whoever else waited did so for a Pixel nobody started (CI, 12-26 and 12-30).
restart_frozen() {
  say "android-app-support: the Pixel stopped answering; starting it again"
  touch "$state/frozen"
  # Nobody else finds it silent before it has started again.
  rm -f "$state/booted"
  systemctl --user restart android-app-support.service
}

# Connects adb's server to the Pixel again when it is stuck (reconnect drops
# the connection, the next register makes a new one), and says in the journal
# what the server sees whenever that changes. "unauthorized" gets twenty
# seconds: register can reach adbd before Android has copied the emulator's
# key into adbd's list. "offline" gets ten minutes while Android starts, as
# adbd is slow then and drops every twenty seconds kept a first start from
# ending (CI, 12-15), and one minute after. A Pixel that goes on from its
# snapshot knows nothing of a connection made before that, and stays "offline"
# for good, so it gets two seconds.
reconnect_stuck() {
  local seen limit=20
  seen=$(adb devices 2> /dev/null | awk -v s="$serial" '$1 == s { print $2 }') || true
  if [ "$seen" != "${last_seen-unset}" ]; then
    last_seen=$seen since=$SECONDS
    say "android-app-support: adb sees the Pixel as ${seen:-absent}"
  fi
  case $seen in
    unauthorized) ;;
    offline)
      limit=600
      if [ -e "$state/booted" ]; then limit=60; fi
      if [ -e "$state/resumed" ]; then limit=2; fi
      ;;
    *) return 0 ;;
  esac
  [ $((SECONDS - since)) -ge "$limit" ] || return 0
  since=$SECONDS
  adb -s "$serial" reconnect > /dev/null 2>&1 || true
}

