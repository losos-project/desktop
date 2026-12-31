# The packages of the app supports, for the overlay
# (default.nix): what runs each system, what runs inside it, and what shows
# its apps' windows here.
{
  final,
  prev,
  callWithMold,
}:

{
  # What runs inside Windows for app windows (docs/app-windows.md): a Windows
  # program, so built through mingw-w64, as the Windows installer is.
  windows-app-server = final.pkgsCross.mingw-msvcrt-x86_64.callPackage ./windows-app-server.nix { };
  # What the app supports share: their state, and downloads (the container's
  # image, the guest's system) that outlast a network that goes away.
  losos-app-support = callWithMold ./losos-app-support.nix { };
  # What puts a system to sleep that nobody uses (guest-sleep.nix).
  losos-guest-sleep = callWithMold ./losos-guest-sleep.nix { };
  losos-container-pull = final.callPackage ./container-pull.nix { };
  losos-container-close = final.callPackage ./container-close.nix { };
  losos-draws-with-card = final.callPackage ./draws-with-card.nix { };
  macos-app-support-card = final.callPackage ./macos-app-support-card.nix { };
  losos-container-download = final.callPackage ./container-download.nix { };
  # Windows app support (windows-apps.nix), set up without asking anything.
  windows-app-support = final.callPackage ./windows-app-support.nix { };
  # What draws Windows' apps with the PC's card (docs/windows-graphics.md):
  # the program here, and what is installed in Windows.
  losos-windows-card = callWithMold ./windows-card/host.nix { };
  windows-card-guest = final.callPackage ./windows-card/guest.nix { };
  # A guest's apps and windows on the desktop, from macOS's app server or
  # any other that speaks its protocol (docs/app-windows.md).
  app-windows = callWithMold ./app-windows.nix { };
  # A guest's files for this PC, as a program that needs nothing of the guest
  # (docs/router.md#files).
  serve-files = callWithMold ./serve-files.nix { };
  # macOS app support (macos-apps.nix): macOS in dockur/macos, and
  # its windows through app-windows, or PureDarwin in QEMU.
  puredarwin = final.callPackage ./puredarwin.nix { };
  # PureDarwin's apps in windows of their own: this PC's half, and what is
  # put into PureDarwin.
  puredarwin-apps = callWithMold ./puredarwin-apps.nix { };
  puredarwin-predeploy = final.callPackage ./puredarwin-predeploy.nix { };
  # PureDarwin's end of vsock on this PC. It stopped for good when a program
  # here gave up before PureDarwin had answered; the patch ends that one
  # connection instead. Without `backend_vsock`, which passes connections on
  # to another vsock: PureDarwin's go to a socket file, and that option's
  # tests need a kernel module that a builder may not have.
  vhost-device-vsock = prev.vhost-device-vsock.overrideAttrs (old: {
    cargoBuildNoDefaultFeatures = true;
    cargoCheckNoDefaultFeatures = true;
    patches = (old.patches or [ ]) ++ [ ../patches/vhost-device-vsock-closed-early.patch ];
  });
  macos-app-support = final.callPackage ./macos-app-support.nix { };
  # Apple's other systems (apple-systems.nix), without a virtual machine.
  apple-systems = callWithMold ./apple-systems { };
  # Ubuntu and Fedora (linux-systems.nix), each in QEMU.
  linux-systems = callWithMold ./linux-systems { };
  # Android app support (android-apps.nix): a virtual Pixel of each
  # person's own and its apps as windows. scrcpy and the emulator's sandbox
  # are nixpkgs' packages.
  android-app-support = final.callPackage ./android-app-support.nix {
    inherit (prev) scrcpy buildFHSEnv;
  };
}
