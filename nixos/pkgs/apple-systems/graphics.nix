# The graphics host (docs/apple-systems.md#the-graphics-card): a program on
# the PC that carries out on Vulkan what a system asks of Apple's graphics
# chip with Metal. The library is steelbrain's reims-vgpu with its
# metal2vulkan; the program around it, and the changes to both, are iDroid's.
{
  lib,
  rustPlatform,
  fetchFromGitHub,
  cmake,
  python3,
  rust-jemalloc-sys,
  sdl3,
  vulkan-loader,
  source,
}:

let
  # Both at the commits of iDroid's gpu/sources.lock.
  reims-vgpu = fetchFromGitHub {
    owner = "steelbrain";
    repo = "reims-vgpu";
    rev = "3b899cbdf39314775630789ea9969b660c89e82a";
    hash = "sha256-7knqyLtkkdUuZON/43snM5b8HflV3Yh1g9/fyMZc4Jo=";
  };
  metal2vulkan = fetchFromGitHub {
    owner = "steelbrain";
    repo = "metal2vulkan";
    rev = "2d78d33a4aeacb7a25ba39c3d42dea265a008d6a";
    hash = "sha256-CLFdM8YoawEPLUj38Q2n5ihER1wRU6M4ohhe6VIW3/I=";
  };
in
rustPlatform.buildRustPackage {
  pname = "apple-systems-graphics";
  version = "0.13.0";

  srcs = [
    reims-vgpu
    metal2vulkan
  ];
  # iDroid's changes point the first at `../metal2vulkan`.
  unpackPhase = ''
    runHook preUnpack
    cp -r --no-preserve=mode ${reims-vgpu} reims-vgpu
    cp -r --no-preserve=mode ${metal2vulkan} metal2vulkan
    runHook postUnpack
  '';
  sourceRoot = "reims-vgpu";
  cargoDeps = rustPlatform.fetchCargoVendor {
    src = reims-vgpu;
    hash = "sha256-zzMuO+3pTuus+VS/b5Nvc+W0sH+hpGuuHAEAcU+SJPU=";
  };

  postPatch = ''
    python3 ${source}/gpu/patches/reims-vgpu/android-as-linux.py . \
      reims-vgpu reims-vgpu-c reims-vgpu-graphics reims-vgpu-video reims-vgpu-vulkan
    for name in reims-vgpu metal2vulkan; do
      grep -v -e '^#' -e '^$' ${source}/gpu/patches/$name/series | while read -r change; do
        patch --silent -d ../$name -p1 < ${source}/gpu/patches/$name/$change
      done
    done
    # A nightly compiler's switches, which only make it build faster.
    rm .cargo/config.toml
  '';

  # For the window of SDL's that the library brings, which nothing opens.
  nativeBuildInputs = [
    cmake
    python3
  ]
  ++ sdl3.nativeBuildInputs;
  buildInputs = [ rust-jemalloc-sys ] ++ sdl3.buildInputs;
  dontUseCmakeConfigure = true;

  env.CARGO_PROFILE_RELEASE_DEBUG = "false";
  buildPhase = ''
    runHook preBuild
    cargo rustc --release --offline --locked -j $NIX_BUILD_CORES -p reims-vgpu-c --lib \
      --crate-type cdylib --no-default-features -- -C link-arg=-Wl,-soname,libreims_vgpu.so
    cargo build --release --offline --locked -j $NIX_BUILD_CORES \
      -p reims-vgpu-c -p reims-vgpu-vulkan --no-default-features --bin reims-vgpu-compile
    cp target/release/libreims_vgpu_c.so libreims_vgpu.so

    # iDroid's own display_out.hpp shows pictures in an Android app.
    mkdir -p host/gpu
    cp -r ${source}/kernel host/kernel
    cp -r ${source}/gpu/host host/gpu/host
    chmod -R u+w host
    cp ${./display_out.hpp} host/gpu/host/display_out.hpp
    $CXX -std=c++20 -O2 -Wall -Wno-unused-parameter \
      -I crates/reims-vgpu-graphics/include -I crates/reims-vgpu-c/include \
      -I guest/kext/src -I host/kernel host/gpu/host/gpu-host.cpp -o gpu-host \
      -L . -lreims_vgpu -Wl,-rpath,$out/lib
    runHook postBuild
  '';

  # Its tests need a graphics card, or Apple's compiler.
  doCheck = false;

  installPhase = ''
    runHook preInstall
    install -D -t $out/bin gpu-host target/release/reims-vgpu-compile
    install -D -t $out/lib libreims_vgpu.so
    runHook postInstall
  '';
  # It opens the loader by name when it starts.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath [ vulkan-loader ]} $out/lib/libreims_vgpu.so
  '';

  meta = {
    description = "Carries out Metal's work for Apple's systems on Vulkan";
    homepage = "https://github.com/steelbrain/reims-vgpu";
    license = with lib.licenses; [
      gpl3Plus
      lgpl3Plus
    ];
    platforms = [ "x86_64-linux" ];
    mainProgram = "gpu-host";
  };
}
