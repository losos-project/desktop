#!/usr/bin/env bash
# The verdicts against a fake sysfs and a fake display manager: no root, no
# display. Run with: bash src/losos-login-health/tests/test.sh
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
bin=${LOSOS_LOGIN_HEALTH_BIN:-$here/losos-login-health.sh}

tmp=$(mktemp -d)
manager=
trap 'kill $manager 2> /dev/null || true; rm -rf "$tmp"' EXIT

export LOSOS_LOGIN_HEALTH_SYSFS=$tmp/sys
export LOSOS_LOGIN_HEALTH_SCREEN=$tmp/on-screen
export LOSOS_LOGIN_HEALTH_RECORD=$tmp/shown
export LOSOS_LOGIN_HEALTH_LOOK=0.01

# fresh STATUS: a PC whose one connector says STATUS.
fresh() {
  rm -rf "$tmp/sys" "$tmp/on-screen" "$tmp/shown"
  mkdir -p "$tmp/sys/class/drm/card0/device" "$tmp/sys/class/drm/card0-HDMI-A-1"
  printf '%s\n' "$1" > "$tmp/sys/class/drm/card0-HDMI-A-1/status"
}

# expect good|bad LABEL [WORDS]: the verdict, and what it says.
expect() {
  local want=$1 label=$2 words=${3:-} got=good said
  said=$(bash "$bin" 2>&1) || got=bad
  if [ "$got" != "$want" ] || [[ $said != *"$words"* ]]; then
    printf 'FAIL %s: got %s, want %s\n%s\n' "$label" "$got" "$want" "$said" >&2
    exit 1
  fi
  printf 'ok   %s\n' "$label"
}

fresh connected
echo 41 > "$tmp/on-screen"
expect good "a login screen that stays" "on the screen"
[ -e "$tmp/shown" ] || {
  echo "FAIL the login screen was not remembered" >&2
  exit 1
}

# The same PC after an update whose login screen never connects.
rm "$tmp/on-screen"
expect bad "a login screen that never comes, where one did before"

# One that connects and dies, again and again.
(
  pid=100
  while :; do
    pid=$((pid + 1))
    echo "$pid" > "$tmp/on-screen"
    sleep 0.03
    rm -f "$tmp/on-screen"
    sleep 0.02
  done
) &
manager=$!
expect bad "a login screen that keeps dying"
kill "$manager"
wait "$manager" 2> /dev/null || true
manager=

# A derisk from elsewhere that shows none, until the image's takes over.
fresh connected
: > "$tmp/shown"
printf '#!/bin/sh\necho 9 > "%s/on-screen"\n' "$tmp" > "$tmp/fallback"
chmod +x "$tmp/fallback"
LOSOS_LOGIN_HEALTH_FALLBACK=$tmp/fallback expect good "a derisk that is replaced" "takes over"
# The image's own, which nothing can replace.
rm "$tmp/on-screen"
LOSOS_LOGIN_HEALTH_FALLBACK=false expect bad "a derisk that is not replaced"

# A display manager that is slow, but gets there.
rm -f "$tmp/on-screen"
(
  sleep 1
  echo 7 > "$tmp/on-screen"
) &
manager=$!
expect good "a slow login screen" "on the screen"
wait "$manager"
manager=

fresh disconnected
: > "$tmp/shown"
expect good "no monitor, on a PC that had one" "no display"

fresh connected
rm -r "$tmp/sys/class/drm"
expect good "no graphics at all" "no display"

fresh connected
expect good "a PC that never showed one" "no version has shown"

echo "all losos-login-health tests passed"
