# Windows app support: Windows apps as windows of their own on the desktop
# (docs/windows-apps.md). Windows runs in dockur/windows, a container whose
# QEMU downloads Windows from Microsoft and installs it unattended with an
# answer file. Inside it, windows-app-server sends each window to
# app-windows here (docs/app-windows.md), as macos-app-support does for
# macOS (macos-app-support.nix).
#
# Nothing of Windows is in the image or this repository: dockur fetches it
# from Microsoft when a person first opens the app.
#
# - `windows-app-support` is what each Windows app's entry runs
#   (`windows-app-support open ID`): Windows' container, made the first
#   time, then app-windows against it. derisk's Windows app, which the app
#   grid opens, asks it for `status` and gives it `setup`, `start`, `stop`
#   and `screen` (losos-app-support).
# - `windows-app-support-setup` makes the container and the folder Windows
#   copies its server from, and waits for the server to answer.
# - `install.bat` in that folder, which dockur runs at Windows' first
#   sign-in, installs windows-app-server as a task that starts at every
#   sign-in, with the token that app-windows here holds, and the classic
#   Windows 7 games (win7games.ps1). Nobody types anything in Windows.
{
  lib,
  app-windows,
  losos-app-support,
  losos-container-close,
  windows-app-server,
  writeShellApplication,
  writeText,
  symlinkJoin,
  callPackage,
  coreutils,
  gawk,
  jq,
  libnotify,
  losos-container-download,
  losos-container-pull,
  podman,
  podman-compose,
  systemd,
  image ? (import ./container-images.nix { inherit lib; }).windows,
}:

let
  # `image` is dockur/windows 6.05, which takes VERSION, USERNAME, PASSWORD,
  # LANGUAGE, RAM_SIZE, CPU_CORES, DISK_SIZE and USER_PORTS (its README),
  # and runs C:\OEM\install.bat after its installation.

  # The server's port inside Windows, and here: macOS's container binds 7180
  # on this PC, so Windows' is a port beside it. app-windows is told which.
  guestPort = "7180";
  port = "7181";

  # The container, less what the setup fills in per person. The server's
  # port goes into Windows over QEMU's user network (USER_PORTS) and is bound
  # here on 127.0.0.1 only. Windows' screen has none (container-close.nix).
  compose = builtins.toFile "windows-compose.json" (
    builtins.toJSON {
      name = "windows-app-support";
      services.windows = {
        inherit image;
        container_name = "Windows";
        environment = {
          VERSION = "11";
          VERIFY = "Y"; # Or dockur takes whatever a mirror gives it.
          DISK_SIZE = "64G";
          NETWORK = "user";
          USER_PORTS = guestPort;
        };
        cap_add = [ "NET_ADMIN" ];
        ports = [ "127.0.0.1:${port}:${guestPort}" ];
        stop_grace_period = "120s";
        # A few times only: one that always fails is then over, and said to be.
        restart = "on-failure:5";
        devices = [ "/dev/kvm" ];
      };
    }
  );

  # What dockur runs in Windows at the first sign-in, from C:\OEM
  # (windows-guest-install.nix).
  install = import ./windows-guest-install.nix { inherit writeText guestPort; };

  # app-windows against this Windows, whose apps' entries run the launcher.
  client = "app-windows --prefix windows --name Windows --server 127.0.0.1:${port} --exec windows-app-support";

  keep = callPackage ./windows-app-support-keep.nix { };

  setup = writeShellApplication {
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
        install -m 0644 ${install} "$oem/install.bat"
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

      if ! exists; then
        if ! [ -r /dev/kvm ] || ! [ -w /dev/kvm ]; then
          notify "Windows could not be set up" "This PC has no hardware virtualisation (KVM) for Windows to run on."
          exit 1
        fi
        mkdir -p "$storage"
        losos-app-support windows room # Or nothing is downloaded.

        # The Windows account. Its name is the person's, as far as Windows
        # takes one (letters and digits, at most 20); its password is random
        # and nobody types it: Windows signs in by itself, and the server
        # asks for the token instead.
        user=$(printf %s "$USER" | tr -dc 'A-Za-z0-9' | cut -c1-20)
        [ "''${#user}" -ge 2 ] || user=losos
        password=$(head -c 32 /dev/urandom | base64 | tr -d '+/=\n' | cut -c1-24)

        # Half the PC's memory and processors, within what Windows 11
        # needs and what it makes use of.
        memory=$(awk '/^MemTotal:/ { print int($2 / 1048576 / 2) }' /proc/meminfo)
        memory=$(( memory < 4 ? 4 : memory > 16 ? 16 : memory ))
        cores=$(( $(nproc) / 2 ))
        cores=$(( cores < 2 ? 2 : cores > 8 ? 8 : cores ))

        # Windows in the person's own language where dockur has it.
        case "''${LANG%%[_.@]*}" in
          ar) language=Arabic ;; bg) language=Bulgarian ;; zh) language=Chinese ;;
          hr) language=Croatian ;; cs) language=Czech ;; da) language=Danish ;;
          nl) language=Dutch ;; et) language=Estonian ;; fi) language=Finnish ;;
          fr) language=French ;; de) language=German ;; el) language=Greek ;;
          he) language=Hebrew ;; hu) language=Hungarian ;; it) language=Italian ;;
          ja) language=Japanese ;; ko) language=Korean ;; lv) language=Latvian ;;
          lt) language=Lithuanian ;; nb | nn | no) language=Norwegian ;;
          pl) language=Polish ;; pt) language=Portuguese ;; ro) language=Romanian ;;
          ru) language=Russian ;; sr) language=Serbian ;; sk) language=Slovak ;;
          sl) language=Slovenian ;; es) language=Spanish ;; sv) language=Swedish ;;
          th) language=Thai ;; tr) language=Turkish ;; uk) language=Ukrainian ;;
          *) language=English ;;
        esac

        # JSON is YAML, which is what compose reads the file as. The
        # person's home is shared with Windows as a network drive.
        jq \
          --arg user "$user" --arg password "$password" \
          --arg memory "''${memory}G" --arg cores "$cores" --arg language "$language" \
          --arg storage "$storage:/storage" --arg oem "$oem:/oem" --arg home "$HOME:/shared" \
          --arg download "$state/download:/usr/local/bin/" \
          '.services.windows.environment += {
             USERNAME: $user, PASSWORD: $password,
             RAM_SIZE: $memory, CPU_CORES: $cores, LANGUAGE: $language
           }
           | .services.windows.volumes = [
             $storage, $oem, $home,
             ($download + ("aria2c", "wget") + ":ro")
           ]' \
          ${compose} > "$compose.new"
        # Installed, it keeps its answers: for another language, dockur
        # would put it aside and install a new one.
        if [ -e "$storage/windows.boot" ] && [ -s "$compose" ]; then
          jq '.services.windows.image = "${image}"' "$compose" > "$compose.new"
        fi
        chmod 600 "$compose.new"
        mv "$compose.new" "$compose"

        notify "Setting up Windows" "Windows is downloading and installing itself. This takes a while; you will be told when it is ready."
        losos-container-pull ${image} "$state"
        # A copy, as the container outlives this image's store.
        install -m 0755 ${losos-container-download} "$state/download"
        # In a scope of its own, as Podman leaves what watches a container and
        # forwards its ports with the unit that started it, to end with it. No
        # pod, as one takes no new container after a restart of the PC.
        systemd-run --user --scope --collect --quiet \
          podman-compose --in-pod=false --file "$compose" up --detach || {
          echo "The virtual machine could not be started." > "$state/problem"
          false
        }
      fi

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
  };

  launcher = writeShellApplication {
    name = "windows-app-support";
    runtimeInputs = [
      systemd
      app-windows
      keep
      losos-app-support
      losos-container-close
      podman
      podman-compose
    ];
    text = ''
      if ! [[ ''${1:-} =~ ^(status|stop|screen)$ ]]; then
        # Before anything that may start its container, in this order.
        windows-app-support-keep if-answered
        losos-container-close windows-app-support Windows || true
      fi
      case ''${1:-} in
        status | setup | start | stop | screen) exec losos-app-support windows "$1" ;;
      esac
      # Windows first, its container started if it is stopped, through the
      # setup unit so it carries on while nothing here is open; then
      # app-windows, whose entries for Windows' apps run this again.
      # The setup also runs for a new image, whose server Windows needs.
      from=''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support/oem/from
      if [ "$(cat "$from" 2> /dev/null)" != ${windows-app-server} ] ||
        ! losos-app-support windows ready 2> /dev/null; then
        losos-app-support windows setup
        systemctl --user start --wait windows-app-support-setup.service
        # Stop ends the setup too, and without an error.
        losos-app-support windows ready
      fi
      # It answers, whether or not a setup was there to see it.
      windows-app-support-keep || true
      [ $# -gt 0 ] || set -- show
      exec ${client} "$@"
    '';
  };

in
symlinkJoin {
  pname = "windows-app-support";
  version = "0.1.0";
  paths = [
    launcher
    setup
  ];
  passthru = {
    inherit setup install keep;
  };
  meta = {
    description = "Windows apps as windows of their own, from Windows in a container";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
    mainProgram = "windows-app-support";
  };
}
