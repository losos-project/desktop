# derisk-agent, the Agent: Sonne's agent window, moved into derisk when
# Sonne left the image (docs/agent.md). A build of its own like the
# terminal, so its GPUI and the apps it builds are not unified with the
# shell's features. It draws with GPUI, as derisk-gpui does.
{
  lib,
  rustPlatform,
  pkg-config,
  lld,
  libxkbcommon,
  aws-lc,
  fontconfig,
  libx11,
  libxcb,
  gpuiRuntimeLibs,
  # What every build of derisk shares (../derisk.nix).
  build,
}:

rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk-agent";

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
    # panics unless a system install is there: aws-lc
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
  }
)
