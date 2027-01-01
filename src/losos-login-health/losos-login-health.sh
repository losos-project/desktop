#!/usr/bin/env bash
# Decide whether this start showed a login screen, before boot-complete.target
# marks the version good (nixos/modules/login-health.nix).
#
# derisk's display manager is ready before its first login screen and starts
# another one for as long as they die, so its unit is active either way. What
# it has on the screen is in /run/derisk-dm/on-screen: the PID behind a login
# screen that connected, or behind a session. The same one there for ten
# seconds is a login screen that works.
#
# Not seeing one counts against the version only when all of these hold, so
# that a PC that works is never sent back:
#
#   a display is connected    without one there is no login screen, and
#                             nothing is wrong
#   one was seen before       an earlier start on this PC, of any version,
#                             showed a login screen, so it can
#   five minutes have passed  a slow PC is not a broken one
#
# Two minutes in, LOSOS_LOGIN_HEALTH_FALLBACK gets to replace what shows no
# login screen, a derisk that came after this version
# (nixos/modules/derisk-from-flatpak.nix). Where it did, the five minutes
# start again.
set -euo pipefail

sysfs=${LOSOS_LOGIN_HEALTH_SYSFS:-/sys}
screen=${LOSOS_LOGIN_HEALTH_SCREEN:-/run/derisk-dm/on-screen}
record=${LOSOS_LOGIN_HEALTH_RECORD:-/var/lib/losos-login-health/shown}
# How long one look lasts. The numbers below count looks rather than read
# the clock, which can jump at boot when the network sets it.
look=${LOSOS_LOGIN_HEALTH_LOOK:-1}
settled=10
no_display=30
replace=120
limit=300
fallback=${LOSOS_LOGIN_HEALTH_FALLBACK:-false}

display_connected() {
  local file status
  for file in "$sysfs"/class/drm/card*-*/status; do
    status=
    { read -r status < "$file"; } 2> /dev/null || true
    [ "$status" != connected ] || return 0
  done
  return 1
}

good() {
  printf 'This version may be marked good: %s.\n' "$1"
  exit 0
}

last=
same=0
dark=0
for ((looks = 0; looks < limit; looks++)); do
  now=
  { read -r now < "$screen"; } 2> /dev/null || true
  if [ -n "$now" ] && [ "$now" = "$last" ]; then
    same=$((same + 1))
  else
    same=0
  fi
  last=$now
  if [ "$same" -ge "$settled" ]; then
    # Failing to remember it is no reason to give the version up.
    { : > "$record"; } || true
    good "a login screen or a session is on the screen"
  fi

  if display_connected; then
    dark=0
  else
    dark=$((dark + 1))
  fi
  if [ "$dark" -ge "$no_display" ] && [ -z "$now" ]; then
    good "no display is connected"
  fi
  if [ "$looks" -eq "$replace" ] && [ "$dark" -eq 0 ] && "$fallback"; then
    echo "No login screen stayed on the display: another copy of derisk takes over."
    fallback=false
    looks=0
  fi
  sleep "$look"
done

[ -e "$record" ] || good "no version has shown a login screen on this PC yet"
echo "A display is connected, and no login screen stayed on it. This version is not marked good." >&2
exit 1
