# The package portal: a package that any app hands it opens in the system it
# is for, once the person says yes (nixos/modules/packages.nix,
# docs/packages.md).
#
# Built from src/losos-packages. The systems' own commands, such as
# windows-app-support, are the person's, from the PATH.
{
  lib,
  losos-workspace,
  copyDesktopItems,
  makeDesktopItem,
  makeWrapper,
  bubblewrap,
  cdrkit,
  file,
  libarchive,
  systemd,
}:

let
  # The types it takes, by the names of shared-mime-info and of `file`. The
  # ones after Flatpak's no system here opens, and it says so. A .flatpakref
  # is the Store's.
  mimeTypes = [
    "application/vnd.microsoft.portable-executable"
    "application/x-msdownload"
    "application/x-msi"
    "application/msix"
    "application/msixbundle"
    "application/appx"
    "application/appxbundle"
    "application/vnd.android.package-archive"
    "application/x-ios-app"
    "application/vnd.losos.mac-app+zip"
    "application/x-apple-diskimage"
    "application/x-xar"
    "application/vnd.flatpak"
    "application/vnd.losos.android-parts+zip"
    "application/vnd.debian.binary-package"
    "application/x-rpm"
    "application/vnd.appimage"
    "application/vnd.snap"
    "application/vnd.losos.package-disc"
    "application/vnd.losos.package-archive"
  ];
in
losos-workspace.member {
  pname = "losos-packages";
  version = "0.1.0";

  # What each kind of package is told by, from made-up ones, and the names.
  doCheck = true;
  cargoTestExtraArgs = "-p losos-package-kinds";
  # Makes the discs that the tests look into.
  nativeCheckInputs = [ cdrkit ];

  nativeBuildInputs = [
    copyDesktopItems
    makeWrapper
  ];

  # What opens a package where there is no Store. Not an app of its own, so
  # not in the app grid.
  desktopItems = [
    (makeDesktopItem {
      name = "losos-packages-open";
      desktopName = "Open in Its System";
      exec = "losos-packages open %F";
      icon = "system-software-install";
      inherit mimeTypes;
      noDisplay = true;
    })
  ];

  postInstall = ''
    install -Dm644 ${./packages.xml} $out/share/mime/packages/losos-packages.xml
    { echo "#!$SHELL"; cat ${./mimetype.sh}; } > $out/bin/mimetype
    chmod +x $out/bin/mimetype
    wrapProgram $out/bin/mimetype --prefix PATH : $out/bin:${lib.makeBinPath [ file ]}
    # bsdtar looks into archives, with nothing else to see (src/archive.rs).
    wrapProgram $out/bin/losos-packages --prefix PATH : ${
      lib.makeBinPath [
        bubblewrap
        libarchive
        systemd
      ]
    }
  '';

  passthru = { inherit mimeTypes; };

  meta = {
    description = "Open a package in the system it is for";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-packages";
  };
}
