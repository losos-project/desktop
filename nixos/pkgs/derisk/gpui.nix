# derisk-gpui, as a cargo build of its own. It cannot share derisk's: the
# portal talks to xdg-desktop-portal through ashpd on tokio, and Sonne's
# GPUI through the same ashpd on async-io, and cargo unifies features
# across one build, where ashpd refuses both at once. So this is a second
# package, over the same vendored and compiled crates (dependencies.nix).
{
  lib,
  rustPlatform,
  libpwquality,
  gpuiRuntimeLibs,
  # What every build of derisk shares (../derisk.nix).
  build,
  # What each asks Cargo for (programs.nix).
  programs,
}:

rustPlatform.buildRustPackage (
  build
  // programs.gpui
  // {
    pname = "derisk-gpui";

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
