# LososVsock.kext, the kernel extension that gives PureDarwin vsock, on which
# its apps' windows leave the machine (docs/macos-apps.md#puredarwin). Darwin
# has the sockets, but no driver for the device QEMU gives it.
#
# Built from src/darwin-vsock with LLVM, against the headers in PureDarwin's
# own source. $out/plugins are the lists of what the kernel offers extensions
# (Apple's System.kext), which puredarwin-predeploy.nix needs to join them.
{
  lib,
  stdenvNoCC,
  fetchFromGitHub,
  llvmPackages,
}:

let
  source = fetchFromGitHub {
    owner = "PureDarwin";
    repo = "PureDarwin";
    # The release that puredarwin.nix downloads.
    tag = "v2026.12.1";
    hash = "sha256-/lMsXuIebckQzR0pOTBFGe+Gftwc+xRklGA/mLjD2ps=";
    sparseCheckout = [
      "src/Kernel/xnu/EXTERNAL_HEADERS"
      "src/Kernel/xnu/bsd"
      "src/Kernel/xnu/config/System.kext"
      "src/Kernel/xnu/iokit"
      "src/Kernel/xnu/libkern"
      "src/Kernel/xnu/libsa"
      "src/Kernel/xnu/osfmk"
      "src/Kernel/xnu/pexpert"
      "src/Kernel/Extensions/IOPCIFamily/include"
      "src/Kernel/Extensions/IOVirtIOFamily"
      "src/Libraries/AvailabilityVersions/include"
    ];
  };
  # Headers PureDarwin's build generates from Mach's interface files. The
  # headers here only name them.
  generated = [
    "clock"
    "clock_priv"
    "clock_reply_server"
    "exc_server"
    "host_priv"
    "host_security"
    "mach_exc_server"
    "mach_host"
    "mach_port"
    "notify_server"
    "processor"
    "processor_set"
    "task"
    "thread_act"
    "vm_map"
  ];
in

stdenvNoCC.mkDerivation {
  pname = "darwin-vsock";
  version = "1.0.0";
  src = ../../src/darwin-vsock;

  nativeBuildInputs = [
    # Without nixpkgs' wrapper, which adds flags for Linux.
    llvmPackages.clang-unwrapped
    llvmPackages.lld
    llvmPackages.llvm
  ];

  inherit source generated;
  buildPhase = ''
    runHook preBuild
    source ${./darwin-vsock.sh}
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    contents=$out/LososVsock.kext/Contents
    install -D LososVsock "$contents/MacOS/LososVsock"
    install -m 444 Info.plist "$contents/"
    for plugin in "$xnu"/config/System.kext/PlugIns/*.kext; do
      mkdir -p "$out/plugins/''${plugin##*/}"
      sed -e 's/###KERNEL_VERSION_LONG###/25.5.0/g' -e 's/###KERNEL_VERSION_SHORT###/25.5/g' \
        "$plugin/Info.plist" > "$out/plugins/''${plugin##*/}/Info.plist"
    done
    runHook postInstall
  '';
  # A signature or a rewritten path has no meaning to the kernel.
  dontFixup = true;

  meta = {
    description = "vsock for PureDarwin's kernel, over virtio";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
  };
}
