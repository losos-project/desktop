# The setup: Google's emulator and system image downloaded, checked and
# unpacked, and the Pixel started for the first time.

# The Pixel's data partition, where its apps and their data live, in GiB.
# The emulator makes it at its first start and refuses to unless a fifth
# more than its size is free, so it is not as large as a phone's. The
# final value is computed dynamically in cmd_setup from the space actually
# free (see below); 8 GiB is only the floor.
data_partition=8

# Bytes of `file`, for the download's progress.
size_of() { stat -c %s "$1" 2> /dev/null || echo 0; }

# `url` into `file`, checked against `sha256`, resuming a download a
# stopped setup left. What is shown is `what` and how far it has come.
fetch() {
  local url=$1 sha256=$2 size=$3 file=$4 what=$5
  if [ -e "$file" ] && echo "$sha256  $file" | sha256sum -c --status; then
    return 0
  fi
  curl -fsSL --retry 5 -C - -o "$file" "$url" &
  local curl=$!
  while kill -0 "$curl" 2> /dev/null; do
    progress "Downloading $what: $(numfmt --to=iec "$(size_of "$file")") of $(numfmt --to=iec "$size")" $(($(size_of "$file") * 100 / size))
    sleep 1
  done
  if ! wait "$curl"; then
    # A download that cannot resume (the server sent something else)
    # starts again from nothing next time.
    rm -f "$file"
    progress "Could not download $what. Check the network and open Android app support again."
    return 1
  fi
  if ! echo "$sha256  $file" | sha256sum -c --status; then
    rm -f "$file"
    progress "$what did not download as Google published it. Open Android app support to try again."
    return 1
  fi
}

# Whether the image is there, in the revision this release has. The earlier
# image has no newer one.
has_image() {
  [ -e "$sdk/$system_image/system.img" ] || return 1
  [ "$system_image" = "$earlier_image" ] || [ "$(cat "$sdk/$system_image/.revision" 2> /dev/null)" = @imageRevision@ ]
}

# The emulator and the system image from Google's Android SDK repository,
# the files Android Studio's SDK Manager downloads for the same packages,
# checked against hashes the release pinned. Neither is in the image:
# both are Google's, under the Android SDK licence, which lets a person
# download and use them and does not let anyone hand them on.
cmd_setup() {
  local downloads=$data/downloads
  mkdir -p "$downloads"
  free=$(df --output=avail -k "$data" | tail -1)
  download_term=$(( (@imageSize@ * 3 + @emulatorSize@ * 3) / 1024 ))
  spare=$(( free - download_term ))
  data_partition=$(( spare * 5 / (6 * 1024 * 1024) ))
  if [ "$data_partition" -lt 8 ]; then data_partition=8; fi
  if [ "$data_partition" -gt 32 ]; then data_partition=32; fi
  need=$(( download_term + data_partition * 1024 * 1024 * 6 / 5 ))
  # A setup run again has unpacked its downloads into that space already.
  if [ "$free" -lt "$need" ] && ! has_image; then
    progress "Android needs $(numfmt --to=iec $((need * 1024))) free, and this computer has $(numfmt --to=iec $((free * 1024)))."
    return 1
  fi

  if [ ! -x "$sdk/emulator/emulator" ] || [ "$(cat "$sdk/emulator/.build" 2> /dev/null)" != @emulatorBuild@ ]; then
    fetch @emulatorUrl@ @emulatorSha256@ @emulatorSize@ "$downloads/emulator.zip" "the Android Emulator" || return 1
    progress "Unpacking the Android Emulator"
    rm -rf "$sdk/emulator" "$sdk/emulator.new"
    mkdir -p "$sdk/emulator.new"
    unzip -q "$downloads/emulator.zip" -d "$sdk/emulator.new"
    mv "$sdk/emulator.new/emulator" "$sdk/emulator"
    rmdir "$sdk/emulator.new"
    echo @emulatorBuild@ > "$sdk/emulator/.build"
    rm "$downloads/emulator.zip"
  fi

  if ! has_image; then
    fetch @imageUrl@ @imageSha256@ @imageSize@ "$downloads/system-image.zip" "@imageName@" || return 1
    progress "Unpacking @imageName@"
    rm -rf "${sdk:?}/$system_image" "$sdk/$system_image.new"
    mkdir -p "$sdk/$system_image.new"
    unzip -q "$downloads/system-image.zip" -d "$sdk/$system_image.new"
    # The archive holds one directory, named for the ABI.
    mv "$sdk/$system_image.new"/*/ "$sdk/$system_image"
    rmdir "$sdk/$system_image.new"
    echo @imageRevision@ > "$sdk/$system_image/.revision"
    rm "$downloads/system-image.zip"
  fi

  # Only a new one is slimmed down: what an older one has may be used.
  if [ ! -e "$avd/pixel.avd/userdata-qemu.img" ]; then touch "$state/new"; fi
  make_pixel
  progress "Starting the Pixel for the first time"
  systemctl --user start android-app-support.service
  # Half an hour: Android's first boot prepares every app, and on a slower
  # processor, or a virtual machine running the Pixel's inside it, that took
  # more than the fifteen minutes this used to allow (CI's image on an AMD
  # runner, where the same boot on an Intel one took nine).
  wait_booted 1800 || {
    progress "The Pixel did not start. Open Android app support to try again."
    return 1
  }
  if [ -e "$state/new" ]; then
    slim_pixel
    rm "$state/new"
  fi
  cmd_sync
  notify-send --app-name="Android app support" --icon=phone \
    "Android is ready" "Open Android app support to open your Android apps, or Google Play to get more." || true
}

