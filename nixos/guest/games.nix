# The games machine's guest (docs/games-machine.md): the machine where the
# Epic Games Launcher and Heroic Games Launcher run, so a game store's
# client, its login and its downloads stay out of the host and the person's
# other machines. Fortnite Save the World installs here, from either
# launcher, and its files stay in this machine's disk.
#
# common.nix is the machine; this adds the two launchers. Heroic is
# nixpkgs', free software, in the image. The Epic Games Launcher is not:
# its licence lets nobody pass it on, so the image carries only
# `losos-epic`, which downloads Epic's own AppImage on its first start, and
# the system around it (the way eid.nix does the Slovak eID klient).
{ config, pkgs, ... }:

let
  buildFHSEnv = import ../pkgs/machine-fhs-env.nix {
    inherit pkgs;
    inherit (config.i18n) glibcLocales;
  };

  # What the launcher links from the system. It carries GTK 3, WebKitGTK,
  # GStreamer and most of what they link, but not the C library, X11, the
  # GL and DRM libraries, fontconfig and a few more, and the Proton it
  # downloads to run Windows games needs a Vulkan loader and 32-bit
  # libraries beside them. An FHS environment, since it is built for
  # Debian's file layout.
  env = buildFHSEnv {
    name = "losos-epic-env";
    # The 32-bit half, for Proton.
    multiArch = true;
    targetPkgs =
      p: with p; [
        stdenv.cc.cc.lib
        libx11
        libxcb
        libxcursor
        libxext
        libxi
        libxrandr
        libxrender
        libxcomposite
        libxdamage
        libxfixes
        libxinerama
        libGL
        libgbm
        libdrm
        vulkan-loader
        wayland
        fontconfig
        freetype
        harfbuzz
        fribidi
        expat
        zlib
        gmp
        libgpg-error
        e2fsprogs
        # The launcher's own scripts ask the desktop for its colour scheme
        # with dbus-send and gsettings, and it opens links with xdg-open.
        dbus
        glib
        xdg-utils
        # Proton's Windows games: ask Epic's launcher for one and it runs
        # it through the GE-Proton it downloads.
        alsa-lib
        libpulseaudio
        openssl
        curl
        gnutls
      ];
    multiPkgs =
      p: with p; [
        stdenv.cc.cc.lib
        libx11
        libxcb
        libxext
        libGL
        libgbm
        libdrm
        vulkan-loader
        fontconfig
        freetype
        alsa-lib
        libpulseaudio
        openssl
        gnutls
        zlib
      ];
    runScript = pkgs.writeShellScript "losos-epic-run" ''exec "$@"'';
  };

  # AppRun's gtk hook sets GDK_BACKEND=x11, the only backend the launcher
  # works on, which the guest's xwayland-satellite (common.nix) serves. The
  # launcher keeps its data where it always does, in the user's home.
  launcher = pkgs.writeShellApplication {
    name = "losos-epic";
    runtimeInputs = [
      env
      pkgs.losos-epic-fetch
    ];
    text = ''
      dir=''${XDG_DATA_HOME:-$HOME/.local/share}/losos-epic
      losos-epic-fetch "$dir"
      exec losos-epic-env "$dir/app/AppRun" "$@"
    '';
  };
in
{
  imports = [ ./common.nix ];

  environment.systemPackages = [
    launcher
    (pkgs.makeDesktopItem {
      name = "losos-epic";
      desktopName = "Epic Games Launcher";
      genericName = "Game store";
      comment = "Epic's game store and launcher, for Fortnite Save the World and Epic's other games";
      exec = "losos-epic";
      icon = "applications-games";
      categories = [ "Game" ];
    })
    # Its own desktop entry, and the Wine and Proton environment it runs
    # games in.
    (import ../pkgs/machine-heroic.nix { inherit pkgs buildFHSEnv; })
  ];
}
