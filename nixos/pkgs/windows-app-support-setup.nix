# windows-app-support-setup (windows-app-support.nix): makes Windows' container
# and the folder Windows copies its server from, and waits for that server to
# answer.
{
  writeShellApplication,
  app-windows,
  losos-app-support,
  windows-app-server,
  coreutils,
  gawk,
  jq,
  libnotify,
  losos-container-download,
  losos-container-pull,
  podman,
  podman-compose,
  systemd,
  keep,
  image,
  compose,
  guest,
  client,
}:

let
  # Its container, made when there is none.
  create = import ./windows-app-support-create.nix {
    inherit image compose losos-container-download;
  };
in
writeShellApplication {
  name = "windows-app-support-setup";
  runtimeInputs = [
    app-windows
    coreutils
    gawk
    jq
    keep
    libnotify
    losos-app-support
    losos-container-pull
    podman
    podman-compose
    systemd
  ];
  text = ''
    state=''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support
    compose=$state/compose.yml
    oem=$state/oem
    # Windows' disk.
    storage=''${XDG_DATA_HOME:-$HOME/.local/share}/windows-app-support
    token=''${XDG_CONFIG_HOME:-$HOME/.config}/app-windows/windows/token

    notify() {
      notify-send --app-name=Windows --icon=computer "$1" "$2" || true
    }
    mkdir -p "$state"
    rm -f "$state/problem"
    trap 'notify "Windows could not be set up" "$(cat "$state/problem" 2> /dev/null || echo "See journalctl --user -u windows-app-support-setup.")"' ERR

    exists() {
      podman ps --all --format '{{.Names}}' | grep -x Windows > /dev/null
    }

    # The token app-windows here and the server in Windows share.
    if ! [ -s "$token" ]; then
      mkdir -p "$(dirname "$token")"
      (umask 077 && head -c 32 /dev/urandom | base64 > "$token")
    fi

    # The folder dockur copies to C:\OEM: the installer, the server and the
    # token. Filled again, in place as the container has it mounted, whenever
    # this image brings another server. Only the server's own version talks
    # to app-windows, so a Windows that is set up has to take it too.
    if [ "$(cat "$oem/from" 2> /dev/null)" != ${windows-app-server} ]; then
      mkdir -p "$oem"
      chmod 0700 "$state"
      rm -rf "''${oem:?}"/*
      install -m 0644 ${guest.install} "$oem/install.bat"
      install -m 0644 ${guest.installQuiet} "$oem/install-quiet.bat"
      install -m 0644 ${../../src/app-windows/windows-server/oem/win7games.ps1} "$oem/win7games.ps1"
      # The exe and the mingw runtime DLLs it loads from its own folder
      # (symlinks in the store, so followed).
      cp -L ${windows-app-server}/bin/*.exe ${windows-app-server}/bin/*.dll "$oem/"
      chmod 0755 "$oem"/*.exe "$oem"/*.dll
      install -m 0600 "$token" "$oem/token"
      printf %s ${windows-app-server} > "$oem/from"
      if exists; then
        notify "Update Windows' app server" "On Windows' own screen (Show screen in the Windows app), run this as administrator: "'\\host.lan\Data\.local\state\windows-app-support\oem\install.bat'
      fi
    fi

    ${create}
    # Windows is ready when its app server answers, which it does once
    # Windows has installed itself and run the installer above. Podman
    # opens the server's port with the container, long before that.
    if ! losos-app-support windows wait; then
      notify "Windows stopped while setting up" "Open Windows from the app grid to start it again."
      exit 1
    fi
    # Before anything else: until then, a power cut costs the person this
    # Windows. A failure is in the journal, and the launcher tries again.
    windows-app-support-keep || true
    # Its apps in the app grid, before anyone opens one.
    ${client} apps > /dev/null || true
    if [ -e "$state/unfinished" ]; then
      notify "Windows is ready" "Its apps are in the app grid."
    fi
  '';
}
