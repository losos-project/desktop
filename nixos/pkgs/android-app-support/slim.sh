# What a new Pixel has switched off (docs/android-apps.md, "A slim Pixel").

# Google's apps that come with the Pixel, work in the background whether
# anyone opens them or not, and are no part of what other apps need. Android's
# own `pm disable-user` switches them off, as Settings does: nothing of the
# image is changed, and Google Play turns one on again with its Enable button.
#
# What stays: Google Play and its services, WebView, Chrome, which apps sign
# in with, and Android's own apps. An image that lacks one of these says so,
# and that is all.
slim_pixel() {
  local app unwanted=(
    com.google.android.googlequicksearchbox # Google, its Assistant and Discover
    com.google.android.as com.google.android.as.oss # Suggestions
    com.google.android.apps.bard
    com.google.android.apps.docs
    com.google.android.apps.maps
    com.google.android.apps.messaging
    com.google.android.apps.photos
    com.google.android.apps.tachyon # Meet
    com.google.android.apps.tips
    com.google.android.apps.wellbeing
    com.google.android.apps.youtube.music
    com.google.android.calendar
    com.google.android.feedback
    com.google.android.gm
    com.google.android.projection.gearhead # Android Auto
    com.google.android.videos
    com.google.android.youtube
  )
  progress "Switching off what the Pixel does not need"
  echo "Free before: $(pixel_memory)"
  for app in "${unwanted[@]}"; do
    # Android's core may be starting again (booted).
    switch_off "$app" || { wait_booted 300 && switch_off "$app"; } || true
  done
  echo "Free after: $(pixel_memory)"
}

# Fails when Android could not be asked. A missing app is no failure.
switch_off() {
  local said
  said=$(adb -s "$serial" shell pm disable-user --user 0 "$1" < /dev/null 2>&1 | tr -d '\r' | head -n 1) || true
  echo "$said"
  [[ $said != *"calling service"* && $said != *"find service"* ]]
}

pixel_memory() {
  adb -s "$serial" shell cat /proc/meminfo < /dev/null | tr -d '\r' | awk '/^MemAvailable:/ { print int($2 / 1024) " MB" }'
}
