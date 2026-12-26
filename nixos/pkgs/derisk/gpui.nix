# derisk-gpui, as a cargo build of its own. It cannot share derisk's: the
# portal talks to xdg-desktop-portal through ashpd on tokio, and Sonne's
# GPUI through the same ashpd on async-io, and cargo unifies features
# across one build, where ashpd refuses both at once. Two builds in one
# derivation would still share a target directory and fight over it, so
# this is a second package, vendoring the same Cargo.lock under the same
# name so the vendor derivation is one store path.
{
  lib,
  rustPlatform,
  pkg-config,
  lld,
  libxkbcommon,
  libpwquality,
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
    pname = "derisk-gpui";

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

    # All dlopened: libpwquality by first-boot setup, the rest by GPUI.
    # Vulkan's drivers come from hardware.graphics.
    postFixup = ''
      patchelf --add-rpath ${
        lib.makeLibraryPath (gpuiRuntimeLibs ++ [ libpwquality ])
      } $out/bin/derisk-gpui
    '';

    meta = {
      description = "derisk's core apps as GPUI windows, and the portal's consent dialog";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-gpui";
    };
  }
)
