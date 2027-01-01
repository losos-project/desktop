# The handbook's entry (handbook.nix). @machine@ is Danube's machine, and
# @inside@ what is done in there.
say() {
  # Prints the notification's number. What nobody shows is no reason to stop.
  notify-send --app-name=@name@ --icon=@icon@ --print-id "$@" || true
}

fail() {
  echo "$1" >&2
  say --replace-id="${notice:-0}" -- "The handbook did not open" "$1" > /dev/null
  exit 1
}

machines() {
  busctl --system --json=short --timeout=180 call \
    org.losos.Machines /org/losos/Machines org.losos.Machines "$@"
}

# What the agent in the machine answers.
ask() {
  machines Agent ssu @machine@ "$1" 10 | jq -ce '.data[0] | fromjson | .return'
}

notice=
if ! ask '{"execute":"guest-ping"}' > /dev/null 2>&1; then
  notice=$(say --transient -- "Opening the handbook" "Danube is starting.")
  error=$(machines Start s @machine@ 2>&1) || fail "${error#Call failed: }"
  # As long as derisk waits for a machine.
  end=$((SECONDS + 120))
  until ask '{"execute":"guest-ping"}' > /dev/null 2>&1; do
    if [ "$SECONDS" -ge "$end" ]; then
      fail "Danube is still being set up. That happens once, needs the internet and takes several minutes. Try again then."
    fi
    sleep 1
  done
fi

# As derisk tells an app in a machine (derisk-machines' surroundings.rs).
language=${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}
theme=$(cat "$XDG_RUNTIME_DIR/derisk/theme.json" 2> /dev/null) || theme=
run=$(jq -cn --rawfile inside @inside@ --arg language "$language" --arg theme "$theme" '{
  execute: "guest-exec",
  arguments: {
    path: "/bin/sh",
    arg: ["-c", $inside],
    env: ["PATH=/usr/local/bin:/usr/bin", "LOSOS_LANG=\($language)", "LOSOS_THEME=\($theme)"],
    "capture-output": true
  }
}')
pid=$(ask "$run" | jq -e .pid) || fail "Danube's system did not answer."
while true; do
  now=$(ask "{\"execute\":\"guest-exec-status\",\"arguments\":{\"pid\":$pid}}") ||
    fail "Danube's system did not answer."
  [ "$(jq .exited <<< "$now")" = false ] || break
  sleep 0.2
done
[ "$(jq .exitcode <<< "$now")" = 0 ] ||
  fail "$(jq -r '."err-data" // "" | @base64d' <<< "$now")"

if [ -n "$notice" ]; then
  busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
    org.freedesktop.Notifications CloseNotification u "$notice" > /dev/null || true
fi
