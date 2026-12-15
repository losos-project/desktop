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
# - `windows-app-support` is what the app grid opens, and what each Windows
#   app's entry runs (`windows-app-support open ID`): Windows' container,
#   made the first time, then app-windows against it.
# - `windows-app-support-setup` makes the container and the folder Windows
#   copies its server from, and waits for the server to answer.
# - `install.bat` in that folder, which dockur runs at Windows' first
#   sign-in, installs windows-app-server as a task that starts at every
#   sign-in, with the token that app-windows here holds. Nobody types
#   anything in Windows.
{
  lib,
  pm,
  pm-plugins,
  app-windows,
  windows-app-server,
  writeShellApplication,
  writeText,
  runCommand,
  makeDesktopItem,
  symlinkJoin,
  coreutils,
  diffutils,
  gawk,
  jq,
  libnotify,
  podman,
  podman-compose,
  systemd,
  util-linux,
}:

let
  # dockur/windows 6.05, which takes VERSION, USERNAME, PASSWORD, LANGUAGE,
  # RAM_SIZE, CPU_CORES, DISK_SIZE and USER_PORTS (README in dockur/windows),
  # and runs C:\OEM\install.bat after its installation.
  image = "ghcr.io/dockur/windows:6.05";

  # The server's port inside Windows, and here: macOS's container binds 7180
  # on this PC, so Windows' is a port beside it. app-windows is told which.
  guestPort = "7180";
  port = "7181";

  # pm with the podman plugin, under a configuration of its own, as
  # macos-app-support.nix does. pm runs only plugins its user signed, from
  # their own configuration: its own key, and the plugin signed with it,
  # renewed when the image brings another. The containers are the person's
  # as ever, in their Podman's store.
  containerPm = writeShellApplication {
    name = "pm";
    runtimeInputs = [
      coreutils
      diffutils
      podman
      util-linux
      # What the plugin's steps run besides Podman, which the person's PATH
      # has, beside the setuid newuidmap it needs.
      podman-compose
    ];
    text = ''
      state=''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support
      export XDG_CONFIG_HOME=$state/config
      plugins=$XDG_CONFIG_HOME/pm/plugins
      plugin=${pm-plugins}/share/pm/plugins/podman.wasm
      if ! cmp -s "$plugin" "$plugins/podman.wasm"; then
        mkdir -p "$plugins"
        chmod 0700 "$state"
        # Several things ask at once; one of them sets this up.
        (
          flock 9
          [ -e "$XDG_CONFIG_HOME/pm/signing.key" ] || ${lib.getExe pm} keygen >&2
          if ! cmp -s "$plugin" "$plugins/podman.wasm"; then
            install -m 0644 "$plugin" "$plugins/podman.wasm.new"
            mv "$plugins/podman.wasm.new" "$plugins/podman.wasm"
            ${lib.getExe pm} sign "$plugins/podman.wasm" >&2
          fi
        ) 9> "$state/lock"
      fi
      exec ${lib.getExe pm} "$@"
    '';
  };
  containerPmPath = runCommand "windows-app-support-pm" { } ''
    mkdir -p $out/bin
    ln -s ${lib.getExe containerPm} $out/bin/pm
  '';

  # The container, less what the setup fills in per person. The server's
  # port goes into Windows over QEMU's user network (USER_PORTS) and is bound
  # here on 127.0.0.1 only; the web viewer, which shows Windows' own screen
  # while it installs, goes to any free port, read back from Podman.
  compose = builtins.toFile "windows-compose.json" (
    builtins.toJSON {
      name = "windows-app-support";
      services.windows = {
        inherit image;
        container_name = "Windows";
        environment = {
          VERSION = "11";
          DISK_SIZE = "64G";
          NETWORK = "user";
          USER_PORTS = guestPort;
        };
        cap_add = [ "NET_ADMIN" ];
        ports = [
          "127.0.0.1::8006"
          "127.0.0.1:${port}:${guestPort}"
        ];
        stop_grace_period = "120s";
        restart = "on-failure";
        devices = [ "/dev/kvm" ];
      };
    }
  );

  # What dockur runs in Windows at the first sign-in, from C:\OEM: puts the
  # server and its token in ProgramData, opens its port to the virtual
  # network, and starts it at every sign-in of this account, with the
  # highest rights the account has, which windows of programs run as
  # administrator need to be driven. Run again, it replaces what it
  # installed: the server is renewed with the image.
  install = writeText "install.bat" ''
    @echo off
    rem Installs LosOS's app server in this Windows (docs/windows-apps.md).
    set "DIR=%ProgramData%\LosOS App Server"
    mkdir "%DIR%" 2>nul
    schtasks /end /tn "LosOS App Server" >nul 2>&1
    taskkill /f /im windows-app-server.exe >nul 2>&1
    copy /y "%~dp0windows-app-server.exe" "%DIR%\windows-app-server.exe"
    copy /y "%~dp0*.dll" "%DIR%\"
    copy /y "%~dp0token" "%DIR%\token"
    icacls "%DIR%\token" /inheritance:r /grant:r "*S-1-5-18:F" "*S-1-5-32-544:R"
    netsh advfirewall firewall delete rule name="LosOS App Server" >nul 2>&1
    netsh advfirewall firewall add rule name="LosOS App Server" dir=in action=allow protocol=TCP localport=${guestPort}
    schtasks /create /f /tn "LosOS App Server" /sc onlogon /rl highest /tr "\"%DIR%\windows-app-server.exe\""
    schtasks /run /tn "LosOS App Server"
  '';

  setup = writeShellApplication {
    name = "windows-app-support-setup";
    runtimeInputs = [
      coreutils
      gawk
      jq
      libnotify
      containerPmPath
    ];
    text = ''
      state=''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support
      compose=$state/compose.yml
      oem=$state/oem
      # Windows' disk.
      storage=''${XDG_DATA_HOME:-$HOME/.local/share}/windows-app-support
      token=''${XDG_CONFIG_HOME:-$HOME/.config}/app-windows/windows/token

      notify() {
        notify-send --app-name="Windows app support" --icon=computer "$1" "$2" || true
      }
      trap 'notify "Windows could not be set up" "See journalctl --user -u windows-app-support-setup."' ERR

      exists() {
        pm container list | grep -x Windows > /dev/null
      }

      # The token app-windows here and the server in Windows share.
      if ! [ -s "$token" ]; then
        mkdir -p "$(dirname "$token")"
        (umask 077 && head -c 32 /dev/urandom | base64 > "$token")
      fi

      if ! exists; then
        if ! [ -r /dev/kvm ] || ! [ -w /dev/kvm ]; then
          notify "Windows could not be set up" "This PC has no hardware virtualisation (KVM) for Windows to run on."
          exit 1
        fi
        mkdir -p "$state" "$storage"
        chmod 0700 "$state"

        # The folder dockur copies to C:\OEM: the installer, the server and
        # the token, new from this image each time.
        rm -rf "$oem"
        mkdir -p "$oem"
        install -m 0644 ${install} "$oem/install.bat"
        # The exe and the mingw runtime DLLs it loads from its own folder
        # (symlinks in the store, so followed).
        cp -L ${windows-app-server}/bin/*.exe ${windows-app-server}/bin/*.dll "$oem/"
        chmod 0755 "$oem"/*.exe "$oem"/*.dll
        install -m 0600 "$token" "$oem/token"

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
          '.services.windows.environment += {
             USERNAME: $user, PASSWORD: $password,
             RAM_SIZE: $memory, CPU_CORES: $cores, LANGUAGE: $language
           }
           | .services.windows.volumes = [$storage, $oem, $home]' \
          ${compose} > "$compose.new"
        chmod 600 "$compose.new"
        mv "$compose.new" "$compose"

        notify "Setting up Windows" "Windows is downloading and installing itself. This takes a while; you will be told when it is ready."
        # Podman pulls dockur's image the first time.
        pm container up "$compose"
        fresh=1
      fi

      # Windows is ready when its app server answers, which it does once
      # Windows has installed itself and run the installer above.
      until (exec 3<> /dev/tcp/127.0.0.1/${port}) 2> /dev/null; do
        if [ "$(pm container status Windows 2> /dev/null)" != running ]; then
          notify "Windows stopped while setting up" "Open Windows app support to start it again."
          exit 1
        fi
        sleep 10
      done
      if [ -n "''${fresh:-}" ]; then
        notify "Windows is ready" "Its apps are in the app grid."
      fi
    '';
  };

  launcher = writeShellApplication {
    name = "windows-app-support";
    runtimeInputs = [
      systemd
      app-windows
      containerPmPath
    ];
    text = ''
      # Windows first, its container started if it is stopped, through the
      # setup unit so it carries on while nothing here is open; then
      # app-windows, whose entries for Windows' apps run this again.
      if ! (exec 3<> /dev/tcp/127.0.0.1/${port}) 2> /dev/null; then
        # Podman's own word for its state: "exited" once it has stopped.
        status=$(pm container status Windows 2> /dev/null || true)
        if [ -n "$status" ] && [ "$status" != running ]; then
          pm container start Windows
        fi
        systemctl --user reset-failed windows-app-support-setup.service 2> /dev/null || true
        systemctl --user start --wait windows-app-support-setup.service
      fi
      [ $# -gt 0 ] || set -- show
      exec app-windows --prefix windows --name Windows --server 127.0.0.1:${port} \
        --exec windows-app-support "$@"
    '';
  };

  desktopItem = makeDesktopItem {
    name = "windows-app-support";
    desktopName = "Windows app support";
    comment = "Windows apps as windows of their own";
    exec = "windows-app-support";
    icon = "computer";
    categories = [ "Utility" ];
  };

in
symlinkJoin {
  pname = "windows-app-support";
  version = "0.1.0";
  paths = [
    launcher
    setup
    desktopItem
  ];
  passthru = {
    inherit setup install;
    pm = containerPm;
  };
  meta = {
    description = "Windows apps as windows of their own, from Windows in a container";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
    mainProgram = "windows-app-support";
  };
}
