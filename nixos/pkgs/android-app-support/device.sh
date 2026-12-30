# The Pixel described as Google Play knows a phone, for losos-catalogues: a
# `name=value` on each line, lists between commas. It is what the virtual
# phone says of itself, so Google Play offers what runs on it.

cmd_device() {
  cmd_start
  # One connection for all of it: the Pixel's own shell writes the lines.
  adb -s "$serial" shell "$(device_script)" | tr -d '\r'
}

# Run by Android's shell. Dollar signs are for that one.
# shellcheck disable=SC2016
device_script() {
  cat << 'EOF'
say() { echo "$1=$2"; }
prop() { say "$1" "$(getprop "$2")"; }
list() { say "$1" "$(sort -u | tr '\n' ',')"; }
of() { dumpsys package "$1" | sed -n "s/^ *$2=\([^ ].*\)/\1/p" | head -n 1; }
prop fingerprint ro.build.fingerprint
prop sdk ro.build.version.sdk
prop release ro.build.version.release
prop build ro.build.id
prop abis ro.product.cpu.abilist
prop device ro.product.device
prop product ro.product.name
prop model ro.product.model
prop brand ro.product.brand
prop manufacturer ro.product.manufacturer
prop hardware ro.hardware
prop bootloader ro.bootloader
prop radio gsm.version.baseband
prop gl ro.opengles.version
prop locales ro.product.locale
say play-name "$(of com.android.vending versionName)"
say play-code "$(of com.android.vending versionCode | cut -d ' ' -f 1)"
say services "$(of com.google.android.gms versionCode | cut -d ' ' -f 1)"
size=$(wm size | sed -n 's/^Physical size: //p')
say width "${size%x*}"
say height "${size#*x}"
say density "$(wm density | sed -n 's/^Physical density: //p')"
say kilobytes "$(sed -n 's/^MemTotal: *\([0-9]*\) kB/\1/p' /proc/meminfo)"
say cores "$(nproc)"
pm list libraries | sed 's/^library://' | list libraries
pm list features | sed -n 's/^feature:\([^=]*\).*/\1/p' | list features
dumpsys SurfaceFlinger | grep -o 'GL_[A-Za-z0-9_]*' | list gl-extensions
EOF
}
