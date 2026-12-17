# derisk, the desktop: an adaptive, agent-first Wayland shell on mcsapi's
# Smithay compositor, with its core apps (Files, Settings, Text Editor, System
# Monitor, Calculator) built into the same binary. `derisk-gpui` goes beside
# it: the same core apps as GPUI windows, and the portal's consent dialog
# (`derisk-gpui ask`), which xdg-desktop-portal-derisk runs instead of GTK's
# access dialog when it finds the binary next to `derisk` (docs/index.md).
# `derisk.terminal` is the desktop's terminal, a package of its own,
# `derisk.index` the user service indexing home for the palette, and
# `derisk.agent` the Agent, the window that runs Claude Code on the desktop
# (docs/agent.md).
#
# Pinned by the derisk input in flake.lock and moved by hand, like pm,
# because both derisk and the mcsapi it builds against are moving fast.
# mcsapi comes in through Cargo.lock's git entries, which the cargo vendor
# step fetches and cargoHash covers.
{
  lib,
  rustPlatform,
  # stdenv.hostPlatform says whether this build compiles the x86_64 code the
  # rten-gemm patch (the top-level postPatch) rewrites.
  stdenv,
  fetchurl,
  linkFarm,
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
  # derisk-agent's rustls crypto provider (aws-lc-sys), below.
  aws-lc,
  # derisk's source, at the commit flake.lock pins (sources.nix).
  source,
  # derisk-gpui's GPUI (Zed's) links these, and finds the rest below at
  # run time.
  fontconfig,
  libx11,
  libxcb,
  libxcursor,
  libxi,
  libxrandr,
  vulkan-loader,
  graphene-hardened-malloc,
  # mcsapi-hardened-malloc as the global allocator (nixos/modules/allocator.nix
  # turns it on where the system preloads hardened_malloc).
  withHardenedMalloc ? false,
}:

let
  version = "0.1.0-unstable-2026-10-29";

  # cleanSourceWith gives the source its name, for the build tree's layout.
  # The fetched source is already clean — a fetchGit tree has no .git and no
  # editor droppings — so this only names it.
  src = lib.cleanSourceWith {
    name = "derisk-source";
    src = source;
  };

  # ocrs' two models, with which derisk reads every screenshot's text to
  # black out its secrets (docs/screenshots.md): one finds the words, the
  # other reads each line. ocrs publishes them at unversioned URLs, so the
  # hashes are the pin (docs/trust.md). derisk looks for them in
  # share/derisk/ocr beside its bin.
  ocrModels = linkFarm "ocrs-models" [
    {
      name = "text-detection.onnx";
      path = fetchurl {
        url = "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
        hash = "sha256-qReyPb2VJLRl336SJkGz/ymBYj303tWgI0AE7y/ufP4=";
      };
    }
    {
      name = "text-recognition.onnx";
      path = fetchurl {
        url = "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";
        hash = "sha256-hsFFwu25bIyu1bHruPRNcGQIkiIRRRwwnGJRV91gYcU=";
      };
    }
  ];

  cargoHash = "sha256-Tf9fCLbJvrI3bTSquykMA6DrrF8XUI5yMWZ3Vonmuho=";

  # Fat LTO (Cargo.toml: lto = true) compiles every dependency as bitcode
  # (-C linker-plugin-lto) and links it in one rustc. That link is killed on
  # a 4GB machine, and stripping -C lto only from the final rustc then leaves
  # mold with undefined symbols, because the rlibs contain no object code.
  # These override the release profile, and the wasm-plugin profile that
  # inherits it, so the crates ship ordinary object code. More codegen
  # units and fewer parallel jobs keep peak RSS down on memory-tight hosts.
  cargoEnv = {
    CARGO_PROFILE_RELEASE_LTO = "off";
    CARGO_PROFILE_WASM_PLUGIN_LTO = "off";
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16";
    CARGO_BUILD_JOBS = "1";
  };

  # rten-gemm (rten 0.26.0) does not compile against nixpkgs rustc 1.98 on
  # x86_64: `intrinsic signature mismatch for llvm.x86.avx512.vpdpbusd.512`,
  # which rustc wants in an older shape than the one its own std declares.
  # This rewrites the vendored crate's `_mm512_dpbusd_epi32` into inline asm,
  # e.g. the workaround NUR ships as rten-gemm-no-vnni-intrinsic. The cargo
  # setup hook has, by patch time, copied the vendored source into the build
  # tree, where $cargoDepsCopy reaches it — but the crates sit nested in that
  # tree, not at its top level, so `find` locates them, and a miss fails the
  # build: stdenv's `shopt -s nullglob` would otherwise run the loop zero
  # times in silence, which is what the first CI wiring lost to. Every build
  # below attaches it: the lock's derisk-redact pulls in rten, and cargo
  # unifies features across these builds, so any one of them may pull
  # rten-gemm's x86 code in; where it does not, the patch merely edits
  # vendored source that nothing compiles. The crate's own code is the only
  # x86_64 part here (aarch64 never compiles the AVX-512VNNI path), so the
  # patch applies on x86_64-linux alone.
  rten-gemm-postPatch =
    lib.optionalString (stdenv.hostPlatform.isx86_64 && stdenv.hostPlatform.isLinux)
      ''
        rtenGemmDirs=$(find "$cargoDepsCopy" -type d -name "rten-gemm-*") || exit 1
        if [ -z "$rtenGemmDirs" ]; then
          echo "no rten-gemm-* crate found in \$cargoDepsCopy=$cargoDepsCopy; the rten-gemm patch cannot apply" >&2
          exit 1
        fi
        for d in $rtenGemmDirs; do
          patch -p1 --directory="$d" < ${../patches/rten-gemm-no-vnni.patch}
          # The patch removes this intrinsic's use line and its call in
          # src/i8dot.rs, so a build that would hit the signature mismatch is
          # gone. (The patch's own added comment still names the intrinsic,
          # so the checks look for the value line and the use with the
          # paren'ed call, not the bare name.)
          if grep -rqF 'use std::arch::x86_64::_mm512_dpbusd_epi32' "$d"; then
            echo "rten-gemm at $d still uses the _mm512_dpbusd_epi32 intrinsic after patching" >&2
            exit 1
          fi
          if grep -rqE '_mm512_dpbusd_epi32 *\(' "$d"; then
            echo "rten-gemm at $d still calls _mm512_dpbusd_epi32 after patching" >&2
            exit 1
          fi
          # The replacement is inline asm of this instruction; its absence
          # would mean the patch does not apply to this crate version.
          if ! grep -qF 'vpdpbusd {result}, {a}, {b}' "$d/src/i8dot.rs"; then
            echo "rten-gemm at $d shows no vpdpbusd inline asm after patching" >&2
            exit 1
          fi
        done
      '';

  # What GPUI dlopens at run time, for derisk-gpui and the Agent: Wayland and
  # X11, the font list, and Vulkan's loader (its ICDs come from
  # hardware.graphics).
  gpuiRuntimeLibs = [
    wayland
    libxkbcommon
    libGL
    fontconfig
    vulkan-loader
    libxcb
    libx11
    libxcursor
    libxi
    libxrandr
  ];

  # derisk-gpui, as a cargo build of its own. It cannot share derisk's: the
  # portal talks to xdg-desktop-portal through ashpd on tokio, and Sonne's
  # GPUI through the same ashpd on async-io, and cargo unifies features
  # across one build, where ashpd refuses both at once. Two builds in one
  # derivation would still share a target directory and fight over it, so
  # this is a second package, vendoring the same Cargo.lock under the same
  # name so the vendor derivation is one store path.
  gpui = rustPlatform.buildRustPackage {
    pname = "derisk-gpui";
    inherit version src cargoHash;
    env = cargoEnv;
    postPatch = rten-gemm-postPatch;
    cargoDepsName = "derisk-${version}";

    # `gpui` is what makes it a binary at all: the crate is otherwise only
    # its list of ported apps, which derisk reads.
    cargoBuildFlags = [
      "-p"
      "derisk-gpui"
    ];
    buildFeatures = [ "derisk-gpui/gpui" ];

    # derisk-plugin is among its dependencies, so its build.rs compiles the
    # bundled WebAssembly plugins here too, with lld as below.
    nativeBuildInputs = [
      pkg-config
      lld
    ];
    # Its X11 backend (x11rb, and zed-scap's xcb for screen capture) links
    # libxcb and libX11; libxkbcommon-x11 is in libxkbcommon. Its font list
    # comes from fontconfig, which yeslogic-fontconfig-sys asks pkg-config
    # for at build time and then loads by name. FreeType is compiled in
    # (freetype-sys builds its own).
    # derisk-store brings rustls, so aws-lc-sys, which needs aws-lc as the
    # derisk-agent package's does.
    buildInputs = [
      libxkbcommon
      libxcb
      libx11
      fontconfig
      aws-lc
    ];

    # GPUI dlopens libwayland-client, fontconfig (for the system's font
    # list), Vulkan's loader (the ICDs come from hardware.graphics) and,
    # under XWayland or an X11 session, the X11 libraries x11rb and its
    # cursor code look up by name.
    postFixup = ''
      patchelf --add-rpath ${lib.makeLibraryPath gpuiRuntimeLibs} $out/bin/derisk-gpui
    '';

    meta = {
      description = "derisk's core apps as GPUI windows, and the portal's consent dialog";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-gpui";
    };
  };

  # derisk-terminal, the desktop's terminal, as a build of its own like
  # derisk-gpui: the machine template ships it without the rest of derisk
  # (nixos/guest), and it links none of derisk's compositor.
  terminal = rustPlatform.buildRustPackage {
    pname = "derisk-terminal";
    inherit version src cargoHash;
    env = cargoEnv;
    postPatch = rten-gemm-postPatch;
    cargoDepsName = "derisk-${version}";

    cargoBuildFlags = [
      "-p"
      "derisk-terminal"
    ];
    # Its tests open ptys and read the system's fonts, which the build
    # sandbox has neither of; derisk's own CI runs them.
    doCheck = false;

    postInstall = ''
      install -Dm644 -t $out/share/applications crates/derisk-terminal/data/org.derisk.terminal.desktop
      substituteInPlace $out/share/applications/org.derisk.terminal.desktop \
        --replace-fail "Exec=derisk-terminal" "Exec=$out/bin/derisk-terminal"
    '';

    # winit, glutin and softbuffer dlopen everything they draw with:
    # libwayland-client and libxkbcommon, libEGL (whose vendor library,
    # Mesa's, comes from hardware.graphics), and under X11 the libraries
    # winit and softbuffer look up by name.
    postFixup = ''
      patchelf --add-rpath ${
        lib.makeLibraryPath [
          wayland
          libxkbcommon
          libGL
          libxcb
          libx11
          libxcursor
          libxi
          libxrandr
        ]
      } $out/bin/derisk-terminal
    '';

    meta = {
      description = "derisk's terminal, with Nerd Font glyphs, drawn on the GPU or in software";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-terminal";
    };
  };
  # derisk-index, the user service that indexes the names and text of the
  # files under home for the palette (docs/index.md), as a build of its own
  # like the terminal: derisk links only its client, and a build of both
  # would unify their features and link the search engine into derisk too.
  index = rustPlatform.buildRustPackage {
    pname = "derisk-index";
    inherit version src cargoHash;
    env = cargoEnv;
    postPatch = rten-gemm-postPatch;
    cargoDepsName = "derisk-${version}";

    cargoBuildFlags = [
      "-p"
      "derisk-index"
    ];
    cargoTestFlags = [
      "-p"
      "derisk-index"
    ];

    # derisk-index.socket and derisk-index.service, calling the binary by
    # its store path.
    postInstall = ''
      install -Dm644 -t $out/lib/systemd/user crates/derisk-index/data/systemd/user/*
      substituteInPlace $out/lib/systemd/user/derisk-index.service \
        --replace-fail "ExecStart=derisk-index" "ExecStart=$out/bin/derisk-index"
    '';

    meta = {
      description = "derisk's file index: the names and text of the files under home, for the command palette";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-index";
    };
  };
  # derisk-agent, the Agent: Sonne's agent window, moved into derisk when
  # Sonne left the image (docs/agent.md). A build of its own like the
  # terminal, so its GPUI and the apps it builds are not unified with the
  # shell's features. It draws with GPUI, as derisk-gpui does.
  agent = rustPlatform.buildRustPackage {
    pname = "derisk-agent";
    inherit version src cargoHash;
    env = cargoEnv;
    postPatch = rten-gemm-postPatch;
    cargoDepsName = "derisk-${version}";

    cargoBuildFlags = [
      "-p"
      "derisk-agent"
    ];
    cargoTestFlags = [
      "-p"
      "derisk-agent"
    ];

    # derisk-plugin is among its dependencies (through derisk-gpui), so its
    # build.rs compiles the bundled WebAssembly plugins here too, with lld.
    nativeBuildInputs = [
      pkg-config
      lld
    ];
    #
    # nixpkgs' cargo setup hook forces AWS_LC_SYS_USE_SYSTEM=1 on every
    # aws-lc-sys build, which then refuses to compile its vendored copy and
    # panics unless a system install is there (pm.nix says the same): aws-lc
    # is that install. derisk's lock took aws-lc-sys in with rustls, in
    # derisk-agent only.
    buildInputs = [
      libxkbcommon
      libxcb
      libx11
      fontconfig
      aws-lc
    ];

    # Its desktop entry claims the derisk-agent: links the palette opens.
    postInstall = ''
      install -Dm644 -t $out/share/applications crates/derisk-agent/data/org.derisk.agent.desktop
      substituteInPlace $out/share/applications/org.derisk.agent.desktop \
        --replace-fail "Exec=derisk-agent" "Exec=$out/bin/derisk-agent"
    '';

    # GPUI dlopens what it draws with, as derisk-gpui's does.
    postFixup = ''
      patchelf --add-rpath ${lib.makeLibraryPath gpuiRuntimeLibs} $out/bin/derisk-agent
    '';

    meta = {
      description = "derisk's Agent: build apps, change the desktop and run routines with Claude Code";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-agent";
    };
  };
in

rustPlatform.buildRustPackage {
  pname = "derisk";
  inherit version src cargoHash;
  env = cargoEnv;
  # New-user fixes against the pinned derisk: the Store names how many
  # Flathub apps it read, a machine is not "Started" until its apps are
  # listed, New machine says why it is off, and palette ties prefer a
  # machine's app. cargoHash is unchanged: the patch does not touch
  # Cargo.lock.
  patches = [ ../patches/derisk-new-user.patch ];
  postPatch = rten-gemm-postPatch;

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
    # the same input in the Agent above.
    aws-lc
  ]
  # Linked, and put on the RUNPATH, by the cc wrapper.
  ++ lib.optional withHardenedMalloc graphene-hardened-malloc;

  # winit and glutin dlopen libwayland-client, libxkbcommon and libEGL at run
  # time rather than linking them, so nothing puts them on the RUNPATH and the
  # session would die looking for them. First-boot setup dlopens libpwquality,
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

    # The Text Editor's and Files' desktop entries, which otherwise live
    # only inside the binary: on disk, their MimeType= lines are what lets
    # xdg-open hand them a text file or a folder (desktop.nix's defaults).
    # derisk lists core apps itself and skips these copies.
    for app in editor files store; do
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
