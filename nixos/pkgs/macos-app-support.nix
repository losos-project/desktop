# macOS app support: macOS apps as windows of their own on the desktop
# (docs/macos-apps.md). macOS runs in dockur/macos, a container whose QEMU
# downloads macOS's recovery from Apple's own servers and installs it. Inside
# it, macos-app-server sends each window to app-windows here
# (docs/app-windows.md), as windows-app-server does for Windows
# (windows-app-support.nix).
#
# Nothing of macOS is in the image or this repository: dockur fetches it
# from Apple when a person first opens the app. Apple's licence lets macOS
# run only on Apple hardware, in a virtual machine or not. A computer whose
# firmware does not say Apple made it is asked first: PureDarwin
# (puredarwin.nix), which may run anywhere, or macOS all the same.
#
# - `macos-app-support` is what each macOS app's entry runs
#   (`macos-app-support open ID`): macOS's container, made the first time,
#   then app-windows against it. derisk's macOS app, which the app grid
#   opens, asks it for `status` and gives it `setup`, `start`, `stop`,
#   `screen` and `choose` (losos-app-support).
# - `macos-app-support-choose` is that question (macos-app-support-choose.sh).
# - `macos-app-support-setup` makes the container and the folder macOS
#   shares with it, and waits for macOS's app server to answer.
# - `/Volumes/shared/install` inside macOS builds and installs
#   macos-app-server from this image's own source, as the person's login
#   item, with the token that app-windows here holds.
{
  lib,
  app-windows,
  losos-app-support,
  writeShellApplication,
  writeText,
  symlinkJoin,
  callPackage,
  coreutils,
  gawk,
  gnugrep,
  jq,
  libnotify,
  losos-container-close,
  losos-guest-sleep,
  losos-container-download,
  losos-container-pull,
  macos-app-support-card,
  podman-compose,
  puredarwin,
  systemd,
  image ? (import ./container-images.nix { inherit lib; }).macos,
}:

let
  # `image` is dockur/macos 3.12, which takes VERSION, GPU and USER_PORTS
  # (docs/environment.md in dockur/macos).

  # The server's port, inside macOS and here. app-windows uses it unless
  # told otherwise, so the entries it writes need no address.
  port = "7180";

  # The container, less what the setup fills in per person.
  compose = import ./macos-container.nix { inherit image port; };

  # What the person runs in macOS to have its app server.
  install = import ./macos-guest-install.nix { inherit writeText; };

  setup = import ./macos-app-support-setup.nix {
    inherit
      writeShellApplication
      app-windows
      losos-app-support
      coreutils
      gawk
      gnugrep
      jq
      libnotify
      losos-container-download
      losos-container-pull
      macos-app-support-card
      podman-compose
      systemd
      choose
      share
      image
      compose
      install
      ;
  };

  share = callPackage ./macos-app-support-share.nix { };

  choose = writeShellApplication {
    name = "macos-app-support-choose";
    runtimeInputs = [
      coreutils
      libnotify
    ];
    text = builtins.readFile ./macos-app-support-choose.sh;
  };

  launcher = writeShellApplication {
    name = "macos-app-support";
    runtimeInputs = [
      systemd
      app-windows
      losos-app-support
      choose
      puredarwin
      losos-container-close
      losos-guest-sleep
      macos-app-support-card
      # Podman comes from the image's PATH, as above.
      podman-compose
    ];
    text = ''
      # Before anything that may start its container.
      if ! [[ ''${1:-} =~ ^(status|stop|screen)$ ]]; then
        losos-container-close macos-app-support macOS >&2 || true
        macos-app-support-card >&2 || true
      fi
      case ''${1:-} in
        choose) macos-app-support-choose forget && exec losos-app-support macos setup ;;
        status | setup | start | stop | screen) exec losos-app-support macos "$1" ;;
      esac
      system=$(macos-app-support-choose)
      if [ "$system" != macos ]; then
        case ''${1:-} in
          open | files) exec puredarwin "$@" ;;
        esac
        # Its apps are in the app grid once it answers.
        losos-app-support macos setup
        exec losos-app-support macos wait
      fi

      # macOS first, its container started if it is stopped, through the
      # setup unit so it carries on while nothing here is open; then
      # app-windows, whose entries for macOS's apps run this again.
      # The setup also runs for a new image, whose server macOS needs.
      from=''${XDG_STATE_HOME:-$HOME/.local/state}/macos-app-support/shared-from
      if [ "$(cat "$from" 2> /dev/null)" != ${app-windows.src} ] ||
        ! losos-app-support macos ready > /dev/null 2>&1; then
        # On standard output `files` speaks SFTP, and nothing else may.
        losos-app-support macos setup >&2
        systemctl --user start --wait macos-app-support-setup.service >&2
      fi
      [ $# -gt 0 ] || set -- show
      # A file takes as long as it takes, with no window to keep it awake.
      [ "$1" != send ] || exec losos-guest-sleep using macos app-windows --exec macos-app-support "$@"
      exec app-windows --exec macos-app-support "$@"
    '';
  };

in
symlinkJoin {
  pname = "macos-app-support";
  version = "0.1.0";
  paths = [
    launcher
    setup
    puredarwin
  ];
  passthru = {
    inherit setup install share;
  };
  meta = {
    description = "macOS apps as windows of their own, from macOS in a container";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
    mainProgram = "macos-app-support";
  };
}
