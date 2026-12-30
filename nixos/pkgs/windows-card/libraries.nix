# The DLLs that Windows' programs of one word size draw with: Vulkan and
# OpenGL from Mesa, and DXVK and vkd3d-proton, which make Direct3D 8 to 12
# into Vulkan. windows-card-server has programs look for theirs here before
# they look in System32 (docs/windows-graphics.md).
{
  runCommand,
  stdenv,
  writeText,
  callPackage,
  dxvk_2,
  mesa,
  directx-headers,
  venus-protocol,
  wine,
}:

let
  # Where vulkan-1.dll finds the driver: beside this file.
  driver = writeText "losos_icd.json" (
    builtins.toJSON {
      file_format_version = "1.0.1";
      ICD = {
        library_path = ".\\vulkan_losos.dll";
        api_version = "1.4.0";
      };
    }
  );
  # Linked into each of them, so that none is unloaded while the program that
  # let go of it runs.
  stay = stdenv.mkDerivation {
    name = "windows-card-stay";
    src = ../../../src/windows-card/libraries;
    buildPhase = "$CC -Wall -Wextra -Werror -O2 -c stay.c";
    installPhase = "install -D -t $out stay.o";
  };
  staying =
    library:
    library.overrideAttrs (old: {
      env = (old.env or { }) // {
        NIX_LDFLAGS = "${old.env.NIX_LDFLAGS or ""} ${stay}/stay.o -lkernel32";
      };
    });
  sources = map staying [
    (callPackage ./mesa.nix { inherit mesa directx-headers venus-protocol; })
    (callPackage ./vulkan-loader.nix { })
    (callPackage ./vkd3d-proton.nix { inherit wine; })
    dxvk_2
  ];
in
runCommand "windows-card-libraries-${stdenv.hostPlatform.system}"
  {
    nativeBuildInputs = [ stdenv.cc.bintools ];
  }
  ''
    mkdir $out
    for source in ${toString sources}; do
      cp -L "$source"/bin/*.dll $out/
    done
    cp ${driver} $out/losos_icd.json
    # Each must be there, and may ask for no DLL that Windows lacks.
    for name in d3d8 d3d9 d3d10core d3d11 d3d12 d3d12core dxgi opengl32 \
      libgallium_wgl vulkan-1 vulkan_losos; do
      ${stdenv.cc.targetPrefix}objdump -p $out/$name.dll | grep "DLL Name" > names
      if grep -iE "mcfgthread|libgcc|libstdc|winpthread" names; then exit 1; fi
    done
    # vulkan-1.dll looks for exactly this name; a 32-bit compiler adds @8.
    ${stdenv.cc.targetPrefix}objdump -p $out/vulkan_losos.dll |
      grep -E "\bvk_icdGetInstanceProcAddr$"
  ''
