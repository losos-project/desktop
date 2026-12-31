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
  losos-guest-sleep,
  windows-app-server,
  windows-card-guest,
  writeShellApplication,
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

  # The container, less what the setup fills in per person.
  compose = import ./windows-container.nix {
    inherit image port guestPort;
  };

  # What dockur runs in Windows at the first sign-in, from C:\OEM
  # (windows-guest-files.nix).
  files = callPackage ./windows-guest-files.nix {
    inherit windows-app-server windows-card-guest guestPort;
  };

  # app-windows against this Windows, whose apps' entries run the launcher.
  client = "app-windows --prefix windows --name Windows --server 127.0.0.1:${port} --exec windows-app-support";

  keep = callPackage ./windows-app-support-keep.nix { };
  card = callPackage ./windows-app-support-card.nix {
    inherit podman-compose systemd;
    windows-card-qemu = callPackage ./windows-card/qemu.nix { };
  };

  setup = import ./windows-app-support-setup.nix {
    inherit
      writeShellApplication
      app-windows
      losos-app-support
      coreutils
      gawk
      jq
      libnotify
      losos-container-download
      losos-container-pull
      podman
      podman-compose
      systemd
      keep
      image
      compose
      card
      files
      client
      ;
  };

  launcher = writeShellApplication {
    name = "windows-app-support";
    runtimeInputs = [
      systemd
      app-windows
      card
      keep
      losos-app-support
      losos-container-close
      losos-guest-sleep
      podman
      podman-compose
    ];
    text = ''
      if ! [[ ''${1:-} =~ ^(status|stop|screen)$ ]]; then
        # Podman runs nothing in a container that sleeps.
        losos-guest-sleep wake windows || true
        # Before anything that may start its container, in this order.
        windows-app-support-keep if-answered >&2
        losos-container-close windows-app-support Windows >&2 || true
        windows-app-support-card >&2 || true
      fi
      case ''${1:-} in
        status | setup | start | stop | screen) exec losos-app-support windows "$1" ;;
      esac
      # Windows first, its container started if it is stopped, through the
      # setup unit so it carries on while nothing here is open; then
      # app-windows, whose entries for Windows' apps run this again.
      # The setup also runs for a new image, whose server Windows needs.
      from=''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support/oem/from
      if [ "$(cat "$from" 2> /dev/null)" != ${files} ] ||
        ! losos-app-support windows ready > /dev/null 2>&1; then
        # On standard output `files` speaks SFTP, and nothing else may.
        losos-app-support windows setup >&2
        systemctl --user start --wait windows-app-support-setup.service >&2
        # Stop ends the setup too, and without an error.
        losos-app-support windows ready >&2
      fi
      # It answers, whether or not a setup was there to see it.
      windows-app-support-keep >&2 || true
      [ $# -gt 0 ] || set -- show
      # A file or a disc takes as long as it takes, with no window to keep
      # it awake.
      [[ $1 != send && $1 != open-file ]] || exec losos-guest-sleep using windows ${client} "$@"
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
    inherit setup files keep card;
  };
  meta = {
    description = "Windows apps as windows of their own, from Windows in a container";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
    mainProgram = "windows-app-support";
  };
}
