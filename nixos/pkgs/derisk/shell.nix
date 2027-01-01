# derisk itself: the compositor and session, its headless commands, its portal
# backend and the privacy display's face counter.
{
  lib,
  rustPlatform,
  pkg-config,
  lld,
  libxkbcommon,
  wayland,
  libGL,
  libinput,
  udev,
  libgbm,
  seatd,
  libdrm,
  linux-pam,
  libpwquality,
  aws-lc,
  fontconfig,
  libx11,
  libxcb,
  libxcursor,
  libxi,
  libxrandr,
  vulkan-loader,
  graphene-hardened-malloc,
  withHardenedMalloc,
  # ../derisk.nix's: what every build of derisk shares, the OCR models, and the
  # packages of their own that go with it.
  build,
  ocrModels,
  gpui,
  terminal,
  index,
  agent,
  source,
}:

rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk";
    # New-user fixes against the pinned derisk (machine start-up, palette
    # ties). cargoHash is unchanged: Cargo.lock is not touched.
    patches = [ ../../patches/derisk-new-user.patch ];

    # derisk and its portal backend, xdg-desktop-portal-derisk. `host` is the
    # compositor; without it the binary has only the headless commands. It is
    # named through its package because cargo refuses a bare feature name when
    # more than one package is built. derisk-faces is the privacy display's
    # face counter, which the session runs from beside its own executable
    # while one of the display's conditions holds (docs/sign-in.md).
    cargoBuildFlags = [
      "-p"
      "derisk"
      "-p"
      "derisk-portal"
      "-p"
      "derisk-faces"
      "-p"
      "derisk-plugin"
    ];
    buildFeatures = [ "derisk/host" ] ++ lib.optional withHardenedMalloc "derisk/hardened-malloc";

    # build.rs compiles the palette's and the overview's plugins (plugins/ in
    # the same workspace and Cargo.lock, so the vendored crates cover them) for
    # wasm32-unknown-unknown. nixpkgs' rustc carries that target's std but links
    # it with `lld` from PATH rather than a bundled rust-lld.
    nativeBuildInputs = [
      pkg-config
      lld
      # libfacedetection-sys compiles libfacedetection's vendored C++ and
      # generates its bindings with bindgen, which needs libclang and the C++
      # headers' include paths.
      rustPlatform.bindgenHook
    ];
    buildInputs = [
      libxkbcommon
      wayland
      libGL
      # The top bar is GPUI's, drawn inside the session (smithay-gpui): its
      # X11 backend links libxcb, and fontconfig lists the fonts.
      libxcb
      libx11
      fontconfig
      libinput
      udev
      libgbm
      seatd
      libdrm
      # The lock screen checks passwords through PAM.
      linux-pam
      # tinycode's ureq 2 brings rustls and aws-lc-sys into the shell too; see
      # the same input in agent.nix.
      aws-lc
    ]
    # Linked, and put on the RUNPATH, by the cc wrapper.
    ++ lib.optional withHardenedMalloc graphene-hardened-malloc;

    # winit and glutin dlopen libwayland-client, libxkbcommon and libEGL at run
    # time rather than linking them, so nothing puts them on the RUNPATH and the
    # session would die looking for them. Password checks dlopen libpwquality,
    # as homed does, to say a password homed would refuse is too weak while it
    # is typed (docs/first-boot.md). GPUI, which draws the top bar, dlopens
    # Vulkan's loader (the ICDs come from hardware.graphics), fontconfig and the
    # X11 libraries by name too.
    postFixup = ''
      patchelf --add-rpath ${
        lib.makeLibraryPath [
          wayland
          libxkbcommon
          libGL
          libpwquality
          vulkan-loader
          fontconfig
          libxcb
          libx11
          libxcursor
          libxi
          libxrandr
        ]
      } $out/bin/derisk
    '';

    # The units call plain `derisk`; give them the store path so they work
    # without the user's PATH.
    postInstall = ''
      # derisk and the portal look for derisk-gpui beside their own executable
      # (derisk's host::gpui_apps, derisk-portal's access::dialog_program).
      ln -s ${gpui}/bin/derisk-gpui $out/bin/derisk-gpui

      # The OCR models screenshots are redacted with, where derisk looks.
      install -Dm644 -t $out/share/derisk/ocr ${ocrModels}/*

      # The time of the commit: an app opens from here when its Flatpak is
      # older (derisk's packed.rs).
      echo ${toString source.lastModified} > $out/share/derisk/built

      # The desktop entries of the apps that open files, which otherwise live
      # only inside the binary: on disk, their MimeType= lines are what lets
      # xdg-open hand them a file, a folder or a link (desktop.nix's
      # defaults).
      # derisk lists core apps itself and skips these copies.
      for app in editor files settings store viewer; do
        install -Dm644 -t $out/share/applications crates/derisk-apps/data/org.derisk.$app.desktop
        substituteInPlace $out/share/applications/org.derisk.$app.desktop \
          --replace-fail "Exec=derisk " "Exec=$out/bin/derisk "
      done

      install -Dm644 -t $out/lib/systemd/user crates/derisk/data/systemd/user/* crates/derisk-portal/data/systemd/user/*
      substituteInPlace $out/lib/systemd/user/derisk-agent.service \
        --replace-fail "ExecStart=derisk " "ExecStart=$out/bin/derisk "

      # The portal backend. xdg.portal links share/xdg-desktop-portal from
      # extraPortals and configPackages, and D-Bus wants an absolute Exec=.
      install -Dm644 -t $out/share/xdg-desktop-portal/portals crates/derisk-portal/data/portal/derisk.portal
      install -Dm644 -t $out/share/xdg-desktop-portal crates/derisk-portal/data/portal/derisk-portals.conf
      install -Dm644 -t $out/share/dbus-1/services crates/derisk-portal/data/dbus-1/services/*
      substituteInPlace $out/share/dbus-1/services/org.freedesktop.impl.portal.desktop.derisk.service \
        --replace-fail "Exec=xdg-desktop-portal-derisk" "Exec=$out/bin/xdg-desktop-portal-derisk"
      substituteInPlace $out/lib/systemd/user/xdg-desktop-portal-derisk.service \
        --replace-fail "ExecStart=xdg-desktop-portal-derisk" "ExecStart=$out/bin/xdg-desktop-portal-derisk"
    '';

    passthru = {
      inherit
        ocrModels
        gpui
        terminal
        index
        agent
        ;
    };

    meta = {
      description = "Adaptive, agent-first Wayland desktop environment built on mcsapi";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk";
    };
  }
)
