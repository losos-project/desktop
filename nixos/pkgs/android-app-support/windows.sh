# The windows on the desktop: one for each app, and one for the whole phone.

# One app in a window of its own: scrcpy makes a display on the Pixel for
# it alone, starts the app there and shows only that display, which grows
# and shrinks with the window (--flex-display), so the app lays itself out
# as for a screen of the window's size. scrcpy's server on the Pixel
# encodes the display as H.264 and the window decodes it with FFmpeg. The
# window's app_id is android.PACKAGE, which its desktop entry's
# StartupWMClass names, so the desktop shows it with the app's name and
# icon. Closing it closes the display and the app with it.
#
# The display has no system decorations: Android 17 gives a display that
# has them its own home screen and taskbar, which came up over the app,
# and the window showed the Pixel's wallpaper instead of the app.
#
# Sound comes from the emulator itself, so no window forwards it: every
# window would forward all of it.
cmd_run() {
  local package=${1:?usage: android-app-support run PACKAGE}
  cmd_start
  local name
  name=$(name_of "$package")
  SDL_APP_ID=android.$package exec scrcpy -s "$serial" \
    --new-display=@windowWidth@x@windowHeight@/@windowDensity@ --flex-display \
    --no-vd-system-decorations --start-app="$package" --no-audio \
    --window-title="${name:-$package}" --stay-awake \
    > >(start_late "$package" >&2) 2>&1
}

# scrcpy's server waits a second for its new display before starting the
# app, and gives up with "No known display id" when Android takes longer to
# make it, as a busy or freshly resumed Pixel does. The window then shows
# the display's empty home screen. This passes scrcpy's log on to the
# journal and, when that happens, starts the app on the display once scrcpy
# names it.
start_late() {
  local package=$1 line missed='' display='' activity
  while IFS= read -r line; do
    printf '%s\n' "$line"
    case $line in
      *"No known display id to start app"*) missed=1 ;;
      *"New display:"*"(id="*")"*)
        display=${line##*(id=}
        display=${display%%)*}
        ;;
    esac
    if [ -n "$missed" ] && [ -n "$display" ]; then
      # adb shell forwards its input, which here is scrcpy's log.
      activity=$(adb -s "$serial" shell cmd package resolve-activity --brief \
        -c android.intent.category.LAUNCHER "$package" < /dev/null | tr -d '\r' | tail -1)
      adb -s "$serial" shell am start --display "$display" -n "$activity" < /dev/null > /dev/null || true
      missed=''
    fi
  done
}

# The phone's own screen, home screen and all, as the Pixel shows it.
cmd_phone() {
  cmd_start
  SDL_APP_ID=android-app-support exec scrcpy -s "$serial" --no-audio \
    --window-title="@deviceName@" --stay-awake
}

