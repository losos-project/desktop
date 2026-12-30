# Packages this repository builds itself. They are the programs under
# github.com/losos-project (this tree, plus the derisk and mcsapi
# inputs). GTK, Qt, Limine, QEMU and WebKit stay nixpkgs' builds, so
# they substitute from cache.nixos.org. A patch of one of those used to
# rebuild it and everything callPackage'd against it.
final: prev:
let
  # The component sources, at the commits flake.lock pins (sources.nix).
  sources = import ./sources.nix;
  # What this overlay builds itself links with mold too, Rust and C alike:
  # callWithMold hands a package nixpkgs' stdenv and a rustPlatform on it,
  # both through useMoldLinker, so buildRustPackage's cc, which rustc links
  # with, carries -fuse-ld=mold. Only the arguments a package
  # asks for are passed, so a new one needs nothing beyond being called
  # through here. Nothing else in nixpkgs is touched, so it all still
  # substitutes from cache.nixos.org.
  moldStdenv = final.stdenvAdapters.useMoldLinker final.stdenv;
  rustPlatformMold =
    jobs:
    let
      rp = final.makeRustPlatform {
        inherit (final) rustc cargo;
        stdenv = moldStdenv;
      };
      # Every Cargo build runs `jobs` jobs, whatever the package asks for.
      # nixpkgs' hooks pass NIX_BUILD_CORES to cargo as -j, which wins over
      # CARGO_BUILD_JOBS, so both are set. Tests run one at a time.
      setCargoJobs =
        args:
        let
          env =
            (args.cargoEnv or { })
            // (args.env or { })
            // {
              CARGO_BUILD_JOBS = toString jobs;
              RUST_TEST_THREADS = "1";
              NIX_BUILD_CORES = toString jobs;
            };
        in
        builtins.removeAttrs args [ "cargoEnv" ]
        // {
          inherit env;
          dontUseCargoParallelTests = true;
        };
    in
    rp
    // {
      buildRustPackage =
        args:
        rp.buildRustPackage (
          if builtins.isFunction args then finalAttrs: setCargoJobs (args finalAttrs) else setCargoJobs args
        );
    };
  callWithJobs =
    jobs:
    final.lib.callPackageWith (
      final
      // {
        stdenv = moldStdenv;
        rustPlatform = rustPlatformMold jobs;
      }
    );
  # One job, because Rust builds on every core can run the host out of memory.
  callWithMold = callWithJobs 1;
in
{
  # The Rust programs under src/, one workspace and one build of their
  # dependencies (workspace.nix).
  losos-workspace = import ./workspace.nix {
    pkgs = final;
    inherit (sources) crane;
  };
  # Four jobs: the hungriest of its five builds, derisk-gpui, peaked at 4 GB
  # with four (measured 2026-12-25). CI builds one at a time in 16 GB.
  derisk = callWithJobs 4 ./derisk.nix { source = sources.derisk; };
  losos-installer = callWithMold ./losos-installer.nix { };
  # Reports a problem on the desktop as a GitHub issue (docs/reporting.md).
  losos-report = callWithMold ./losos-report.nix { };
  losos-security = callWithMold ./losos-security.nix { };
  losos-hardware = callWithMold ./losos-hardware.nix { };
  # Chooses the DRM/KMS card the compositor scans out on, at each session start.
  losos-kms = final.callPackage ./losos-kms.nix { };
  # Phinger cursors with the middle-finger hand on hover (docs/cursor-theme.md).
  losos-phinger-cursors = final.callPackage ./losos-phinger-cursors.nix { };
  # Peripherals in machines of their own: the host's router and the
  # machines' halves (docs/peripherals.md).
  losos-peripherals = callWithMold ./losos-peripherals.nix { };
  # The gaming machine: a Windows machine with a graphics card of its own
  # (docs/gaming-machine.md).
  losos-gaming = callWithMold ./losos-gaming.nix { };
  # Focus mode: background work waits while a game or an editor runs
  # (docs/focus-mode.md).
  losos-focus = callWithMold ./losos-focus.nix { };
  # A person's folders as Flatpak apps see them (docs/flatpak-folders.md).
  losos-folders = callWithMold ./losos-folders.nix { };
  # Powertop, ASPM and undervolting while on battery, undone on AC
  # (docs/battery.md).
  losos-power = callWithMold ./losos-power.nix { };
  # The Windows installer's Linux build, for its tests and for installing
  # into a disk image; the .exe is windows-installer.nix's.
  losos-windows-installer = callWithMold ./losos-windows-installer.nix { };
  losos-swap = callWithMold ./losos-swap.nix { };
  # /home over several disks (docs/layout.md).
  losos-home-disks = callWithMold ./losos-home-disks.nix { };
  # losos, the terminal client for LosOS boxes (docs/losos-boxes.md),
  # written in the LosOS repository.
  losos = callWithMold ./losos.nix { };
  # Admin/panes web export, pinned to losos channel/daily; not in the image yet.
  losos-admin-panes = final.callPackage ./losos-admin-panes.nix { };
  # Finds those boxes over mDNS and offers each one as an application.
  losos-boxes = callWithMold ./losos-boxes.nix { };
  # Company accounts: LosOS Login on a box, as homed records here
  # (docs/company.md).
  losos-login-bridge = callWithMold ./losos-login-bridge.nix { };
  # Fetches the Slovak eID klient, which no image may carry.
  losos-eid-fetch = final.callPackage ./losos-eid-fetch.nix { };
  # Fetches the Epic Games Launcher, which no image may carry (docs/games-machine.md).
  losos-epic-fetch = final.callPackage ./losos-epic-fetch.nix { };
  # Flatpak with a stricter sandbox around its apps (docs/flatpak-sandbox.md).
  flatpak = final.callPackage ./flatpak-hardened.nix { inherit (prev) flatpak; };
  # It only builds with Flatpak's library and runs nothing of it, so it stays
  # the build nixpkgs tested, and the cache has.
  xdg-desktop-portal = prev.xdg-desktop-portal.override { inherit (prev) flatpak; };
  # Xwayland for X11 apps, listening on its folder's socket alone. The abstract
  # one, which has no folder, is every app's that has the network, and Flatpak
  # keeps those from its apps with an error that makes an X11 app give up
  # before it tries the other (docs/flatpak-sandbox.md).
  xwayland-satellite = prev.xwayland-satellite.override {
    xwayland = final.writeShellScriptBin "Xwayland" ''
      exec ${final.lib.getExe prev.xwayland} "$@" -nolisten local
    '';
  };
  # Each Flatpak app in a libkrun machine of its own (docs/app-machines.md).
  losos-app-machine = callWithMold ./losos-app-machine.nix { };
  # The Agent's machine's channels to the desktop, both ends (docs/agent.md).
  losos-agent-machine = callWithMold ./losos-agent-machine.nix { };
  # The host's way into its service machines: `nmcli` on the host runs in
  # the network machine (docs/network-machine.md).
  losos-vm-call = callWithMold ./losos-vm-call.nix { };
  # Runs the OS's own commands as root for an administrator
  # (docs/privileges.md).
  losos-admin-call = callWithMold ./losos-admin-call.nix { };
  # The network machine's init and daemon, in place of NetworkManager there.
  losos-netd = callWithMold ./losos-netd.nix { };
  # The files machine's init and daemon: the storage it is given, mounted
  # there and served to the host (docs/files-machine.md).
  losos-filesd = callWithMold ./losos-filesd.nix { };
  # sys-vpn's program (docs/vpn.md): the providers, the check of their
  # WireGuard files on the host, and the tunnel in the machine.
  losos-vpn = callWithMold ./losos-vpn.nix { };
  # The portals' dialogs in a machine of their own, sys-portal, for the
  # host's apps and every machine's (docs/portal-machine.md).
  losos-portal = callWithMold ./losos-portal.nix { };
  # The host's security keys and smart card readers, lent to its machines
  # (docs/tokens.md).
  losos-tokens = callWithMold ./losos-tokens.nix { };
  # Keeps machines apart on libvirt's network by their label
  # (machine-labels.nix).
  losos-machine-labels = callWithMold ./losos-machine-labels.nix { };
  # Makes, lists, starts, stops and removes the machines (docs/hypervisor.md).
  losos-machine = callWithMold ./losos-machine.nix { };
  # What runs inside Windows for app windows (docs/app-windows.md): a Windows
  # program, so built through mingw-w64, as the Windows installer is.
  windows-app-server = final.pkgsCross.mingwW64.callPackage ./windows-app-server.nix { };
  # What the app supports share: their state, and downloads (the container's
  # image, the guest's system) that outlast a network that goes away.
  losos-app-support = callWithMold ./losos-app-support.nix { };
  losos-container-pull = final.callPackage ./container-pull.nix { };
  losos-container-close = final.callPackage ./container-close.nix { };
  losos-container-download = final.callPackage ./container-download.nix { };
  # Windows app support (windows-apps.nix), set up without asking anything.
  windows-app-support = final.callPackage ./windows-app-support.nix { };
  # A guest's apps and windows on the desktop, from macOS's app server or
  # any other that speaks its protocol (docs/app-windows.md).
  app-windows = callWithMold ./app-windows.nix { };
  # Schizo mode's way out through the person's LosOS edge: in the Tor
  # gateway, each connection over Tor to the edge's onion exit.
  losos-edge-chain = callWithMold ./losos-edge-chain.nix { };
  # macOS app support (macos-apps.nix): macOS in dockur/macos, and
  # its windows through app-windows, or PureDarwin in QEMU.
  puredarwin = final.callPackage ./puredarwin.nix { };
  macos-app-support = final.callPackage ./macos-app-support.nix { };
  # This repository's documentation, offline; built by Node, nothing to link.
  losos-docs = final.callPackage ./losos-docs.nix { };
  # Fedora's Microsoft-signed shim, which starts LosOS's signed Limine with
  # Secure Boot on (secure-boot.nix). Unpacked, not built.
  shim-signed = final.callPackage ./shim-signed.nix { };
  # Post-build Secure Boot signing CLI for UKIs, installer ISOs, and disk images.
  losos-desktop-sign = final.callPackage ./losos-desktop-sign.nix { };
  # Android app support (android-apps.nix): a virtual Pixel of each
  # person's own and its apps as windows. scrcpy and the emulator's sandbox
  # are nixpkgs' packages.
  android-app-support = final.callPackage ./android-app-support.nix {
    inherit (prev) scrcpy buildFHSEnv;
  };
  # Danube for the image is the Danube machine, against Arch's WPE WebKit
  # (danube-machine.nix); this build, against nixpkgs' wpewebkit from the
  # binary cache, is the Flatpak's payload (flatpak/apps.nix).
  danube = callWithMold ./danube.nix { };
  # The LosOS part of org.losos.Platform, over the mirrored Flathub
  # Platform (flatpak/runtime.nix), and every app the image ships as a
  # Flatpak on it (flatpak/apps.nix, export.nix).
  flatpakRuntimeOverlay = import ./flatpak/runtime.nix { pkgs = final; };
  flatpakApps = import ./flatpak/apps.nix { pkgs = final; };
  # The mirror/publish commands as Nix shell applications
  # (flatpak/runtime-script.nix, flatpak/build-script.nix).
  flatpakRuntimeScript = import ./flatpak/runtime-script.nix {
    pkgs = final;
    overlay = final.flatpakRuntimeOverlay;
  };
  flatpakBuildScript = import ./flatpak/build-script.nix {
    pkgs = final;
    runtimeScript = final.flatpakRuntimeScript;
  };
  #
  # Danube replaced Uranium, which was Chromium under the OS's name with a
  # native messaging host for derisk's menus (docs/danube.md, "What it
  # replaced"); Chromium could not be drawn inside an mcsapi window, so it
  # is not coming back.
  # QEMU is nixpkgs' build. virt-viewer draws a machine's screen, and the
  # VM tests run headless, so nothing here needs a second QEMU.
  qemu = prev.qemu;
  # The system-wide ad blocker (docs/adblock.md).
  losos-adblock = callWithMold ./losos-adblock.nix { };
  # Backups to a LosOS box (docs/backup.md).
  losos-backup = callWithMold ./losos-backup.nix { };
  x2mcsapi = callWithMold ./x2mcsapi.nix { source = sources.mcsapi; };
  # sonne.nix is gone: Sonne, the project's fork of Zed, took about half a
  # gigabyte of /usr for an editor, and its agent, the part the OS wanted,
  # is derisk's Agent now (derisk.nix, docs/agent.md).
}
