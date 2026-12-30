# macos-app-support-setup (macos-app-support.nix): makes macOS's container and
# the folder macOS shares with it, and waits for macOS's app server to answer.
{
  writeShellApplication,
  app-windows,
  losos-app-support,
  coreutils,
  gawk,
  gnugrep,
  jq,
  libnotify,
  losos-container-download,
  losos-container-pull,
  macos-app-support-card,
  podman-compose,
  systemd,
  choose,
  share,
  image,
  compose,
  install,
}:

writeShellApplication {
  name = "macos-app-support-setup";
  runtimeInputs = [
    app-windows
    choose
    coreutils
    gawk
    gnugrep
    jq
    libnotify
    losos-app-support
    losos-container-pull
    macos-app-support-card
    share
    systemd
    # Podman is the person's own, from the image's PATH, beside the
    # setuid newuidmap it needs.
    podman-compose
  ];
  text = ''
    state=''${XDG_STATE_HOME:-$HOME/.local/state}/macos-app-support
    compose=$state/compose.yml
    shared=$state/shared
    # macOS's disk.
    storage=''${XDG_DATA_HOME:-$HOME/.local/share}/macos-app-support
    token=''${XDG_CONFIG_HOME:-$HOME/.config}/app-windows/macos/token

    notify() {
      notify-send --app-name=macOS --icon=computer "$1" "$2" || true
    }
    mkdir -p "$state"
    rm -f "$state/problem"
    trap 'notify "macOS could not be set up" "$(cat "$state/problem" 2> /dev/null || echo "See journalctl --user -u macos-app-support-setup.")"' ERR

    exists() {
      podman ps --all --format '{{.Names}}' | grep -x macOS > /dev/null
    }

    # Started without the launcher, it is still not set up unasked.
    system=$(macos-app-support-choose) || exit 1
    [ "$system" = macos ] || exec losos-app-support macos setup

    if ! exists && ! { [ -r /dev/kvm ] && [ -w /dev/kvm ]; }; then
      notify "macOS could not be set up" "This PC has no hardware virtualisation (KVM) for macOS to run on. It may be off in the firmware, or, in a virtual machine, on the host."
      exit 1
    fi

    # The token app-windows here and the server in macOS share.
    if ! [ -s "$token" ]; then
      mkdir -p "$(dirname "$token")"
      (umask 077 && head -c 32 /dev/urandom | base64 > "$token")
    fi

    # The folder macOS mounts with mount_9p: the installer, the token and
    # the app server's source. Filled again whenever this image brings
    # another server. Only the server's own version talks to app-windows, so
    # a macOS that is set up has to take it too.
    if [ "$(cat "$state/shared-from" 2> /dev/null)" != ${app-windows.src} ]; then
      macos-app-support-share ${app-windows.src} ${install} "$token" "$shared"
      printf %s ${app-windows.src} > "$state/shared-from"
      if exists; then
        notify "Update macOS's app server" "In macOS, open Terminal and run: sudo mount_9p shared && /Volumes/shared/install"
      fi
    fi

    if ! exists; then
      mkdir -p "$storage"
      losos-app-support macos room # Or nothing is downloaded.
      # Half the PC's memory and processors, within what macOS needs. On an
      # AMD processor its installer hangs with more than 8 GB (dockur/macos'
      # readme), and dockur's QEMU refuses 7 processors.
      memory=$(awk '/^MemTotal:/ { print int($2 / 1048576 / 2) }' /proc/meminfo)
      most=16
      if grep -q '^vendor_id.*AuthenticAMD' /proc/cpuinfo; then most=8; fi
      memory=$(( memory < 4 ? 4 : memory > most ? most : memory ))
      cores=$(( $(nproc) / 2 ))
      cores=$(( cores - cores % 2 ))
      cores=$(( cores < 2 ? 2 : cores > 8 ? 8 : cores ))

      gpu=$(macos-app-support-card wanted)
      devices='[]'
      [ "$gpu" = N ] || devices='["/dev/dri"]'

      jq --arg clock "$(macos-app-support-card clock)" \
        --arg memory "''${memory}G" --arg cores "$cores" --arg gpu "$gpu" \
        --argjson gpu_devices "$devices" --arg download "$state/download:/usr/local/bin/" \
        --arg storage "$storage:/storage" --arg shared "$shared:/shared" \
        '.services.macos.environment += { RAM_SIZE: $memory, CPU_CORES: $cores, GPU: $gpu, CPU_FLAGS: $clock }
         | .services.macos.devices += $gpu_devices
         | .services.macos.volumes = [$storage, $shared, ($download + ("aria2c", "wget") + ":ro")]' \
        ${compose} > "$compose.new"
      mv "$compose.new" "$compose"

      notify "Setting up macOS" "macOS is downloading from Apple. Its own screen opens in a window for its Setup Assistant."
      losos-container-pull ${image} "$state"
      # A copy, as the container outlives this image's store.
      install -m 0755 ${losos-container-download} "$state/download"
      # In a scope and without a pod, as Windows' is (windows-app-support.nix).
      systemd-run --user --scope --collect --quiet \
        podman-compose --in-pod=false --file "$compose" up --detach || {
        echo "The virtual machine could not be started." > "$state/problem"
        false
      }
    fi

    # Until it is set up, macOS's own screen, for its Setup Assistant and
    # the one command that installs the app server.
    if [ -e "$state/unfinished" ]; then
      systemd-run --user --collect --quiet --slice=app.slice -- losos-app-support macos screen || true
      notify "Finish setting up macOS" "When macOS's Setup Assistant is done, open Terminal there and run: sudo mount_9p shared && /Volumes/shared/install"
    fi

    # macOS is ready when its app server answers. Podman opens the
    # server's port with the container, long before that.
    if ! losos-app-support macos wait; then
      notify "macOS stopped" "Open macOS from the app grid to start it again."
      exit 1
    fi
    # Its apps in the app grid, before anyone opens one.
    app-windows --exec macos-app-support apps > /dev/null || true
    if [ -e "$state/unfinished" ]; then
      notify "macOS is ready" "Its apps are in the app grid."
    fi
  '';
}
