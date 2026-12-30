# app-windows, which shows a guest's apps and windows on the desktop
# (docs/app-windows.md): each guest app in the app grid and the palette, and
# each guest window as a window of its own, from a guest that runs an app
# server such as macos-app-server.
#
# Built from src/app-windows, whose crates are members of the root workspace
# (workspace.nix); only the client and what it uses is built here, since the
# servers run inside macOS and Windows.
{
  lib,
  losos-workspace,
  rustPlatform,
  pkg-config,
  ffmpeg-headless,
  libxkbcommon,
  copyDesktopItems,
  makeDesktopItem,
}:

losos-workspace.member {
  pname = "app-windows";
  version = "0.1.0";

  cargoTestExtraArgs = "-p app-windows-ffmpeg -p app-windows-protocol -p app-windows-entries";

  # app-windows-ffmpeg's bindgen reads FFmpeg's headers.
  nativeBuildInputs = [
    pkg-config
    rustPlatform.bindgenHook
    copyDesktopItems
  ];
  # The headless FFmpeg: no SDL or X, nothing that would link the overlay's
  # GTK, and still VA-API, which is what decodes on the GPU.
  buildInputs = [
    ffmpeg-headless
    libxkbcommon
  ];

  # "Open" on a disk image or installer package in Files hands it to macOS,
  # which mounts or installs it (docs/app-windows.md, "Mac packages").
  # Not an app of its own, so not in the app grid; modules/app-windows.nix
  # makes it those types' default.
  desktopItems = [
    (makeDesktopItem {
      name = "app-windows-open-macos";
      desktopName = "Open in macOS";
      exec = "app-windows send %F";
      icon = "computer";
      mimeTypes = [
        "application/x-apple-diskimage"
        "application/x-xar"
      ];
      noDisplay = true;
    })
  ];

  # The protocol, the desktop entries, the key tables, recordings played
  # back, files handed over and a stand-in derisk; no guest or Wayland
  # needed. The macOS
  # workflow (.github/workflows/app-windows.yml) drives real Macs.
  doCheck = true;

  meta = {
    description = "Show a guest system's apps and windows on the desktop";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "app-windows";
  };
}
