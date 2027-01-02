# The Pixel itself: the virtual device's settings, the emulator that runs it,
# and what it draws with.

# The Pixel: an Android Virtual Device as Android Studio makes one from its
# Pixel 10 Pro hardware profile, its screen, density and buttons, with this
# computer's memory and processors in place of the phone's 16 GB: a
# quarter of the memory, between 3 and 8 GiB, and half the processors,
# between 2 and 8. The data partition is a sparse file, as large as a
# phone's storage only once apps fill it.
make_pixel() {
  local memory cpus fit
  memory=$(awk '/^MemTotal:/ { m = int($2 / 1024 / 4); if (m < 3072) m = 3072; if (m > 8192) m = 8192; print m }' /proc/meminfo)
  cpus=$(( $(nproc) / 2 ))
  if [ "$cpus" -lt 2 ]; then cpus=2; fi
  if [ "$cpus" -gt 8 ]; then cpus=8; fi
  # The emulator wants the data partition's size and a fifth over free once
  # the downloads are unpacked, and the unpacked files are larger than the
  # three times their archives that cmd_setup reckoned with (a run on an 80 GB
  # disk was 700 MB short and the emulator refused to start). The size is
  # fitted to what is free now.
  fit=$(( $(df --output=avail -k "$data" | tail -1) * 5 / (6 * 1024 * 1024) ))
  if [ "$fit" -lt "$data_partition" ]; then data_partition=$fit; fi
  if [ "$data_partition" -lt 8 ]; then data_partition=8; fi
  mkdir -p "$avd/pixel.avd"
  [ -e "$avd/pixel.avd/userdata-qemu.img" ] || touch "$new"
  cat > "$avd/pixel.ini" << EOF
avd.ini.encoding=UTF-8
path=$avd/pixel.avd
path.rel=avd/pixel.avd
target=@imageTarget@
EOF
  # Kept across a new setup: what the person installed is in the data
  # partition, and only the settings below change.
  cat > "$avd/pixel.avd/config.ini" << EOF
AvdId=pixel
avd.ini.displayname=@deviceName@
avd.ini.encoding=UTF-8
PlayStore.enabled=@playStore@
abi.type=x86_64
hw.cpu.arch=x86_64
hw.cpu.ncore=$cpus
hw.ramSize=$memory
vm.heapSize=512
hw.device.manufacturer=Google
hw.device.name=@deviceId@
hw.lcd.width=@lcdWidth@
hw.lcd.height=@lcdHeight@
hw.lcd.density=@lcdDensity@
hw.mainKeys=no
hw.keyboard=yes
hw.dPad=no
hw.trackBall=no
hw.camera.back=none
hw.camera.front=none
hw.gps=yes
hw.audioInput=yes
hw.audioOutput=yes
hw.accelerometer=yes
hw.gyroscope=yes
hw.sensors.proximity=yes
hw.battery=yes
hw.gpu.enabled=yes
hw.gpu.mode=auto
image.sysdir.1=$system_image/
tag.id=$(basename "$(dirname "$system_image")")
tag.display=@imageTagDisplay@
disk.dataPartition.size=${data_partition}G
sdcard.size=512M
showDeviceFrame=no
skin.dynamic=yes
skin.name=@lcdWidth@x@lcdHeight@
fastboot.forceColdBoot=no
fastboot.forceFastBoot=yes
EOF
}

# The emulator, as the user unit android-app-support.service runs it: the
# Pixel's screen goes nowhere, since each app's window comes through scrcpy
# instead (cmd_run), and its sound to the person's PipeWire. A clean stop
# (cmd_shutdown) saves a snapshot, which the next start resumes in seconds.
# Only that one does: once the Pixel has run on, the snapshot would take its
# apps and data back to when it was saved. $state/saved holds what the Pixel
# drew with then, as the emulator resumes on nothing else.
#
# With a GPU it draws through it: the emulator's gfxstream renders the
# guest's OpenGL ES and Vulkan with the host's own driver, from
# /run/opengl-driver, so Android's compositor and every app's drawing run
# on the GPU (docs/android-apps.md, "The GPU"). The emulator reaches the
# host's OpenGL through GLX, which on the desktop is Xwayland's, so it
# needs DISPLAY; the unit starts after xwayland-satellite has set it.
# Without a GPU, without Xwayland, or when the person has switched the card
# off for Android in Settings, it draws with SwiftShader on the processor.
# ANDROID_APP_SUPPORT_GPU names the mode instead, and
# ANDROID_APP_SUPPORT_EMULATOR_FLAGS adds to the emulator's command line:
# CI sets `host` on Mesa's llvmpipe, whose Vulkan cannot export the memory
# gfxstream asks for, with `-feature -Vulkan`.
#
# $state/swiftshader, which wait_booted leaves when the emulator died before
# Android had started, makes this one start draw with SwiftShader whatever
# was asked for: gfxstream sometimes gets no OpenGL context from the host's
# GLX, logs "error null ctx" on every call and then crashes reading the
# missing renderer's name (CI's runners on llvmpipe, 10-22). The file goes
# with the start that read it, so the next one tries the GPU again.
#
# A new Pixel starts with an empty disk each time until it has let this
# computer in. Android writes this computer's key to its disk at its first
# start, and never again once the file is there. When that start ended early,
# the file stayed empty, and the Pixel refused this computer for good (CI,
# 12-31: 2 of 15 setups). There is nothing of the person's in it yet.
cmd_emulator() {
  set_up || { say "android-app-support: not set up yet; run android-app-support setup"; exit 1; }
  local gpu=${ANDROID_APP_SUPPORT_GPU:-}
  if [ -z "$gpu" ]; then
    gpu=swiftshader_indirect
    if [ -n "${DISPLAY:-}" ] && losos-draws-with-card org.derisk.android; then gpu=host; fi
  fi
  if [ -e "$state/swiftshader" ]; then
    rm -f "$state/swiftshader"
    gpu=swiftshader_indirect
  fi
  local -a flags
  read -ra flags <<< "${ANDROID_APP_SUPPORT_EMULATOR_FLAGS:-}"
  if [ "$(cat "$state/saved" 2> /dev/null)" != "$gpu" ]; then flags+=(-no-snapshot-load); fi
  if [ -e "$new" ]; then flags+=(-wipe-data); fi
  rm -f "$state/saved" "$state/frozen" "$state/booted" "$state/resumed"
  echo "android-app-support: drawing with -gpu $gpu"
  echo "$gpu" > "$state/gpu"
  # The emulator takes a directory as an SDK only when it has
  # platform-tools, and runs adb from there to tell the person's adb
  # server about the Pixel. This package's adb is that one.
  mkdir -p "$sdk/platform-tools"
  ln -sfn "$(command -v adb)" "$sdk/platform-tools/adb"
  rm -f "$avd"/pixel.avd/*.lock
  exec > >(note_boot) 2>&1
  # The Pixel's DNS is slirp's 10.0.2.3. The emulator's proxy asks resolved
  # on this PC; a nameserver copied from resolv.conf would be the Pixel's
  # own loopback.
  exec @emulatorEnv@ "$sdk/emulator/emulator" -avd pixel -port "$port" \
    -no-window -no-boot-anim -no-metrics -gpu "$gpu" "${flags[@]}" \
    -dns-server 127.0.0.53 -netdelay none -netspeed full
}

# What the Pixel draws with, read inside Android: the renderer its
# compositor got, which names the host's GPU and driver when the emulator
# draws on it ("Android Emulator OpenGL ES Translator (AMD Radeon ...)")
# and SwiftShader when not, and how Android's graphics reach the host.
# With a package, also how long that app's frames took to draw, from its
# own frame statistics since it started.
cmd_gpu() {
  local package=${1:-}
  cmd_start
  adb -s "$serial" shell dumpsys SurfaceFlinger | tr -d '\r' | grep -E '^GLES:' || true
  adb -s "$serial" shell getprop | tr -d '\r' |
    grep -E '^\[(ro\.hardware\.(egl|vulkan)|ro\.opengles\.version|ro\.boot\.(qemu\.gltransport|hardwareegl|hardware\.vulkan)|debug\.hwui\.renderer|ro\.boot\.debug\.hwui\.renderer)\]' || true
  if [ -n "$package" ]; then
    echo "Frames of $package:"
    adb -s "$serial" shell dumpsys gfxinfo "$package" | tr -d '\r' |
      grep -E 'Total frames rendered|Janky frames|(50|90|95|99)th percentile|Pipeline=' || true
  fi
}

# Saves the Pixel and stops it, or kills it when it froze (restart_frozen).
# The emulator saves nothing by itself as it stops when it has no window, so
# it is asked to first. Its answer is OK, or KO and the reason. systemd runs
# this after a crash too, and then names no main process.
cmd_shutdown() {
  if [ -e "$state/frozen" ]; then
    systemctl --user kill --kill-whom=main --signal=KILL android-app-support.service
    return
  fi
  if [ -n "${MAINPID:-}" ] && [ -e "$state/booted" ] && [ ! -e "$new" ]; then
    local answer
    answer=$(adb -s "$serial" emu avd snapshot save default_boot 2>&1 | tr -d '\r') || true
    case $answer in
      OK*) cp "$state/gpu" "$state/saved" ;;
      *) say "android-app-support: the Pixel was not saved and starts from nothing next time: $answer" ;;
    esac
  fi
  adb -s "$serial" emu kill > /dev/null 2>&1 || true
}

