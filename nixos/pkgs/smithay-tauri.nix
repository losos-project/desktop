# smithay-tauri (src/smithay-tauri, docs/smithay-tauri.md): a Smithay
# compositor whose desktop shell is a Tauri webview, and smithay-tauri-ctl,
# the Bun tool that drives it over its socket.
#
# Three pieces, each pinned by a lockfile:
# - ui-deps: node_modules from ui/bun.lock, one fixed-output derivation, the
#   same shape as losos' nix/bun-deps.nix. Only package.json and bun.lock go
#   in, so an edit to the TypeScript never refetches. After a change to
#   bun.lock set `hash = lib.fakeHash`, build, and paste the hash it names.
# - ui: typechecks and tests the TypeScript with Bun, bundles the shell into
#   dist/ and compiles ctl/main.ts into one executable with
#   `bun build --compile`.
# - the Rust package: Cargo.lock pins every crate. tauri::generate_context!
#   embeds ui/dist into the binary, so the compositor, the shell (the same
#   binary run as `smithay-tauri shell`) and its frontend are one file. The
#   check phase runs the unit tests and a headless smoke test: the compositor
#   on the Pixman backend, the real shell, and foot as the managed client.
{
  lib,
  stdenvNoCC,
  rustPlatform,
  bun,
  pkg-config,
  wrapGAppsHook3,
  webkitgtk_4_1,
  gtk3,
  libsoup_3,
  glib,
  glib-networking,
  openssl,
  wayland,
  libxkbcommon,
  pixman,
  libGL,
  libdrm,
  foot,
  dejavu_fonts,
  makeFontsConf,
}:

let
  src = ../../src/smithay-tauri;
  version = "0.1.0";

  ui-deps = stdenvNoCC.mkDerivation {
    pname = "smithay-tauri-ui-node-modules";
    inherit version;
    src = lib.fileset.toSource {
      root = src + "/ui";
      fileset = lib.fileset.unions [
        (src + "/ui/package.json")
        (src + "/ui/bun.lock")
      ];
    };
    nativeBuildInputs = [ bun ];
    impureEnvVars = lib.fetchers.proxyImpureEnvVars;
    dontConfigure = true;
    buildPhase = ''
      runHook preBuild
      export HOME=$TMPDIR BUN_INSTALL_CACHE_DIR=$TMPDIR/bun-cache
      bun install --frozen-lockfile --ignore-scripts --no-progress --no-save
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      mkdir -p $out
      cp -R node_modules $out/
      runHook postInstall
    '';
    # As Bun left it, so the hash depends on bun.lock alone.
    dontFixup = true;
    outputHash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    outputHashAlgo = "sha256";
    outputHashMode = "recursive";
  };

  ui = stdenvNoCC.mkDerivation {
    pname = "smithay-tauri-ui";
    inherit version;
    src = lib.fileset.toSource {
      root = src;
      fileset = lib.fileset.unions [
        (src + "/ui")
        (src + "/tests/fixtures")
      ];
    };
    sourceRoot = "source/ui";
    nativeBuildInputs = [ bun ];
    dontConfigure = true;
    buildPhase = ''
      runHook preBuild
      export HOME=$TMPDIR
      cp -R ${ui-deps}/node_modules .
      chmod -R u+w node_modules
      bun --bun tsc --noEmit
      bun test
      bun build.ts
      bun build --compile --minify ctl/main.ts --outfile bin/smithay-tauri-ctl
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      mkdir -p $out/bin
      cp -R dist $out/dist
      cp bin/smithay-tauri-ctl $out/bin/
      runHook postInstall
    '';
    # A `bun build --compile` executable is Bun's own ELF with the bundle
    # appended; strip and patchelf would cut the bundle off.
    dontStrip = true;
    dontPatchELF = true;
    meta.mainProgram = "smithay-tauri-ctl";
  };
in
rustPlatform.buildRustPackage {
  pname = "smithay-tauri";
  inherit version src;

  cargoLock.lockFile = src + "/Cargo.lock";

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook3
  ];
  buildInputs = [
    webkitgtk_4_1
    gtk3
    libsoup_3
    glib
    glib-networking
    openssl
    wayland
    libxkbcommon
    pixman
    libGL
    libdrm
  ];

  preBuild = ''
    rm -rf ui/dist
    cp -R ${ui}/dist ui/dist
  '';

  doCheck = true;
  nativeCheckInputs = [ foot ];
  # The smoke test runs the shell's WebKitGTK and foot with no session
  # around them: a private runtime dir, fonts, and no bubblewrap sandbox
  # for WebKit's helper processes (the build sandbox has no user namespaces
  # to give it).
  preCheck = ''
    export XDG_RUNTIME_DIR=$(mktemp -d) HOME=$(mktemp -d)
    export FONTCONFIG_FILE=${makeFontsConf { fontDirectories = [ dejavu_fonts ]; }}
    export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
    export SMITHAY_TAURI_SHOTS=$TMPDIR/shots
    export LD_LIBRARY_PATH=${
      lib.makeLibraryPath [
        wayland
        libxkbcommon
        libGL
      ]
    }
  '';

  postInstall = ''
    ln -s ${ui}/bin/smithay-tauri-ctl $out/bin/smithay-tauri-ctl
  '';

  passthru = { inherit ui ui-deps; };

  meta = {
    description = "Smithay Wayland compositor with a Tauri webview desktop shell";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "smithay-tauri";
  };
}
