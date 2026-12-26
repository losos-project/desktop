# derisk-terminal, the desktop's terminal, as a build of its own like
# derisk-gpui: the machine template ships it without the rest of derisk
# (nixos/guest), and it links none of derisk's compositor.
{
  lib,
  rustPlatform,
  libxkbcommon,
  wayland,
  libGL,
  libx11,
  libxcb,
  libxcursor,
  libxi,
  libxrandr,
  # What every build of derisk shares (../derisk.nix).
  build,
}:

rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk-terminal";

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
  }
)
