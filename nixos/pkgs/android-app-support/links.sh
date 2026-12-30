# An address opened on the Pixel, such as an app's page in Google Play.

# Returns once the Pixel has said which app opens it. The window stays, so
# it is a unit of its own rather than a child of whoever asked.
cmd_open_url() {
  local url=${1:?usage: android-app-support open-url URL}
  # Android's shell reads the address once more.
  case $url in
    *[!A-Za-z0-9:/?=\&._%+~,@#-]*) say "android-app-support: not an address"; exit 2 ;;
  esac
  cmd_start
  local package
  package=$(adb -s "$serial" shell cmd package resolve-activity --brief \
    -a android.intent.action.VIEW -d "'$url'" | tr -d '\r' | tail -1)
  case $package in
    */*) ;;
    *) say "android-app-support: no app on the Pixel opens this address"; exit 1 ;;
  esac
  systemd-run --user --quiet --collect \
    ${WAYLAND_DISPLAY:+--setenv=WAYLAND_DISPLAY} ${DISPLAY:+--setenv=DISPLAY} \
    "$0" link "${package%%/*}" "$url"
}

# The window itself, as cmd_run's. The address goes to the new display as
# soon as scrcpy names it.
cmd_link() {
  local package=$1 url=$2 name
  name=$(name_of "$package")
  SDL_APP_ID=android.$package exec scrcpy -s "$serial" \
    --new-display=@windowWidth@x@windowHeight@/@windowDensity@ --flex-display \
    --no-vd-system-decorations --no-audio \
    --window-title="${name:-$package}" --stay-awake \
    > >(open_on_display "$url" >&2) 2>&1
}

open_on_display() {
  local line display
  while IFS= read -r line; do
    printf '%s\n' "$line"
    case $line in
      *"New display:"*"(id="*")"*)
        display=${line##*(id=}
        display=${display%%)*}
        # adb shell forwards its input, which here is scrcpy's log.
        adb -s "$serial" shell am start --display "$display" \
          -a android.intent.action.VIEW -d "'$1'" < /dev/null > /dev/null || true
        ;;
    esac
  done
}
