# shellcheck shell=bash
# The virtual Pixel of a person's own, on a CI runner with KVM: the image's own
# package and user units, under the runner's own systemd user manager, with
# Xvfb standing in for Xwayland. Read by tools/android-app-support-test and
# tools/android-app-trial/run, which set `out`, the folder for the logs.
#
# Needs: Nix, adb, jq, Xvfb, /dev/kvm, a user manager (loginctl
# enable-linger), unprivileged user namespaces, and Mesa at
# /run/opengl-driver.
# shellcheck disable=SC2154,SC2034 # out is the script's, xvfb is for it

step() { printf '\n== %s\n' "$*"; }
fail() {
  printf '::error::%s\n' "$*"
  exit 1
}

pixel_build() {
  local config=".#nixosConfigurations.losos-desktop-x86_64.config" package units unit file
  step "Building the image's android-app-support and its user units"
  package=$(nix build --no-link --print-out-paths .#legacyPackages.x86_64-linux.android-app-support)
  export PATH=$package/bin:$PATH
  units=$HOME/.config/systemd/user
  mkdir -p "$units"
  for unit in android-app-support.service android-app-support-setup.service android-app-support-apps.service android-app-support-adb.service; do
    file=$(nix build --no-link --print-out-paths "$config.systemd.user.units.\"$unit\".unit")
    install -m 0644 "$file/$unit" "$units/$unit"
  done
  systemctl --user daemon-reload

  # The desktop's Xwayland, which the emulator draws through with GLX, and
  # what the user manager would have from xwayland-satellite.
  export DISPLAY=:99
  Xvfb "$DISPLAY" -screen 0 1600x1200x24 -nolisten tcp &
  xvfb=$!
  sleep 2
  systemctl --user set-environment DISPLAY="$DISPLAY" ANDROID_APP_SUPPORT_GPU=host \
    "ANDROID_APP_SUPPORT_EMULATOR_FLAGS=-feature -Vulkan"
}

# The units' log, kept with the screenshots and, when a step fails, printed
# here too, since the emulator's own reasons for stopping are only there.
# The runner's journald may keep a user's log only in the system journal.
pixel_journal() {
  local status=$?
  journalctl --user --no-pager -o short-monotonic -u 'android-app-support*' > "$out/journal.txt" 2>&1 || true
  if ! grep -q 'android-app-support' "$out/journal.txt"; then
    # shellcheck disable=SC2024 # the file is the runner user's, as it should be
    sudo -n journalctl --no-pager -o short-monotonic "_UID=$(id -u)" > "$out/journal.txt" 2>&1 || true
  fi
  if [ "$status" -ne 0 ]; then
    echo "::group::The units' log"
    # Without leaving out the line the emulator's libunwind writes each
    # time llvmpipe compiles a shader, which is most of the log on a
    # runner with no GPU.
    grep -v '__unw_add_dynamic_fde' "$out/journal.txt" | tail -n 300
    echo "::endgroup::"
  fi
}

pixel_set_up() {
  local start last status state detail
  step "Setting Android up, as the Android app does the first time"
  android-app-support status
  systemctl --user start android-app-support-setup.service
  start=$SECONDS
  last=
  while :; do
    status=$(android-app-support status)
    state=$(jq -r .state <<< "$status")
    detail=$(jq -r .detail <<< "$status")
    if [ "$state $detail" != "$last" ]; then
      printf '[%4ds] %s: %s\n' $((SECONDS - start)) "$state" "$detail"
      last="$state $detail"
    fi
    case $state in
      running) break ;;
      failed | unsupported) fail "the setup stopped: $detail" ;;
    esac
    [ $((SECONDS - start)) -lt 2400 ] || fail "the setup took more than 40 minutes"
    sleep 5
  done
  echo "Set up and booted in $((SECONDS - start)) s"
  if systemctl --user is-active android-app-support-setup.service; then
    fail "the setup unit is still running after the Pixel booted"
  fi
}
