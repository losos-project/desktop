# Mesa for Windows' programs that draw with the PC's graphics card
# (docs/windows-graphics.md), built by mingw-w64 for one word size: Venus,
# which passes Vulkan on, through this repository's src/windows-card/vulkan,
# and zink, which makes OpenGL into Vulkan.
#
# Everything is linked in, as a Windows program that loads these brings its
# own idea of where other DLLs are.
{
  lib,
  stdenv,
  mesa,
  directx-headers,
  venus-protocol,
  meson,
  ninja,
  bison,
  flex,
  glslang,
  buildPackages,
  windows,
}:

stdenv.mkDerivation {
  pname = "windows-card-mesa";
  inherit (mesa) version src;

  patches = [ ../../patches/mesa-windows-card.patch ];
  postPatch = ''
    cp ${../../../src/windows-card/vulkan}/* src/virtio/vulkan/
    cp -r --no-preserve=mode ${directx-headers.src} subprojects/DirectX-Headers-1.0
    cp -r --no-preserve=mode ${venus-protocol.src} subprojects/venus-protocol-1.1.3
    patchShebangs .
  '';

  strictDeps = true;
  nativeBuildInputs = [
    meson
    ninja
    bison
    flex
    glslang
    (buildPackages.python3.withPackages (p: [
      p.mako
      p.packaging
      p.pyyaml
    ]))
  ];
  buildInputs = [ windows.pthreads ];

  mesonAutoFeatures = "disabled";
  mesonBuildType = "release";
  mesonFlags = [
    (lib.mesonOption "platforms" "windows")
    (lib.mesonOption "min-windows-version" "10")
    (lib.mesonOption "vulkan-drivers" "virtio")
    (lib.mesonOption "gallium-drivers" "zink")
    (lib.mesonOption "video-codecs" "")
    (lib.mesonBool "opengl" true)
    (lib.mesonOption "default_library" "static")
    # What only stores or reads files here, and brings a library each.
    (lib.mesonEnable "expat" false)
    (lib.mesonEnable "shader-cache" false)
    (lib.mesonEnable "xmlconfig" false)
    (lib.mesonEnable "zlib" false)
    (lib.mesonEnable "zstd" false)
  ];
  env.NIX_LDFLAGS = "-L${lib.getLib windows.mcfgthreads}/lib";
  preConfigure = ''
    export NIX_CFLAGS_LINK="$NIX_CFLAGS_LINK -static"
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/bin
    cp src/virtio/vulkan/libvulkan_virtio.dll $out/bin/vulkan_losos.dll
    cp src/gallium/targets/wgl/libgallium_wgl.dll $out/bin/
    cp src/gallium/targets/libgl-gdi/opengl32.dll $out/bin/
    runHook postInstall
  '';

  # Only what Windows itself has may be asked for.
  doInstallCheck = true;
  installCheckPhase = ''
    ! $OBJDUMP -p $out/bin/*.dll | grep "DLL Name" |
      grep -iE "mcfgthread|libgcc|libstdc|winpthread"
  '';

  meta = {
    description = "Vulkan and OpenGL in Windows, drawn by the PC's graphics card";
    license = lib.licenses.mit;
    platforms = lib.platforms.windows;
  };
}
