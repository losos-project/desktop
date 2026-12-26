# What nvidia.nix takes from NVIDIA's production driver: its userspace
# without the parts that no desktop session loads, the GPUs that it
# supports, and the platforms that its EGL draws through.
{ pkgs, base }:

{
  # The userspace half, less what nothing in a desktop session loads. Every
  # PC downloads this with each update, so the parts for compute and for
  # other display servers come out: OpenCL and its ICD (an app that wants it
  # ships it in its Flatpak runtime, as Flathub's NVIDIA GL extension does),
  # OptiX, the CUDA debugger, Vulkan SC (the safety-critical variant, which
  # no ICD file even names), the DLSS DLLs for Wine, and the X server's GLX
  # module (Xorg is not in the image). That is about 210 MB of 784. GL, EGL,
  # GLES, Vulkan with ray tracing, GBM, CUDA and NVDEC/NVENC stay: VA-API on
  # NVIDIA decodes through CUDA. Nothing kept links against what is removed
  # (readelf -d over every library).
  nvidia = base.overrideAttrs (old: {
    postFixup = (old.postFixup or "") + ''
      rm -f $out/lib/libnvidia-opencl.so* $out/etc/OpenCL/vendors/nvidia.icd
      rm -f $out/lib/libnvoptix.so* $out/lib/nvoptix.bin
      rm -f $out/lib/libcudadebugger.so*
      rm -f $out/lib/libnvidia-vksc-core.so*
      rm -rf $out/lib/nvidia/wine
      rm -f $out/lib/libglxserver_nvidia.so* $out/lib/xorg/modules/extensions/libglxserver_nvidia.so*
    '';
  });

  # The device IDs of every GPU the driver supports, from the table NVIDIA
  # ships inside the installer. Its current branch lists only Turing and
  # newer; the older chips it still names carry a "legacybranch" and are
  # left out. Reading NVIDIA's table rather than a range of IDs means a card
  # newer than this driver, which nouveau might drive and this driver
  # cannot, is not handed to it.
  supportedGpus =
    pkgs.runCommand "nvidia-${base.version}-supported-gpus.json"
      {
        nativeBuildInputs = [
          pkgs.jq
          pkgs.libarchive
          pkgs.zstd
        ];
      }
      ''
        # The installer extracts itself with a zstd binary it carries, which
        # cannot run in the build sandbox; the archive starts at the line its
        # header names, as nixpkgs' own unpacking of it does.
        skip=$(sed 's/^skip=//; t; d' ${base.src})
        tail -n +$skip ${base.src} | bsdtar -xf - supported-gpus/supported-gpus.json
        jq '[.chips[] | select(.legacybranch == null) | .devid] | unique' \
          supported-gpus/supported-gpus.json > $out
        # An empty list would quietly leave every card on nouveau.
        test "$(jq length $out)" -gt 0
      '';

  # The EGL external platforms: how NVIDIA's EGL reaches Wayland (egl-wayland
  # and its successor egl-wayland2, which does explicit sync) and GBM, which
  # derisk's compositor scans out through. Not egl-x11: derisk has no
  # XWayland.
  eglPlatforms = pkgs.symlinkJoin {
    name = "nvidia-egl-external-platforms";
    paths = with pkgs; [
      egl-wayland
      egl-wayland2
      egl-gbm
    ];
  };
}
