# derisk-agent, the Agent: Sonne's agent window, moved into derisk when
# Sonne left the image (docs/agent.md). A build of its own like the
# terminal, so its GPUI and the apps it builds are not unified with the
# shell's features. It draws with GPUI, as derisk-gpui does.
{
  lib,
  rustPlatform,
  gpuiRuntimeLibs,
  # What every build of derisk shares (../derisk.nix).
  build,
  # What each asks Cargo for (programs.nix).
  programs,
}:

rustPlatform.buildRustPackage (
  build
  // programs.agent
  // {
    pname = "derisk-agent";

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
