# Linux's usbip modules with two faults repaired that Linux 7.4 still has, and
# 7.3 had: pulling a device out while it is in use makes the kernel of the USB
# machine read memory it gave back, and its usbip stops for good.
#
# They take the place of the kernel's own, under the same names, in the
# machine's module tree: lib.hiPrio decides which file wins there. Under
# updates/, the usual place, nixpkgs' aggregateModules would leave out the
# certificates of as many other modules, and the kernel would refuse those.
# So modules.cer, the kernel's list of certificates, gets these added here.
#
# Only these modules are built, not the kernel, which stays cache.nixos.org's.
# A kernel that has a repair makes its patch fail here: remove it then.
{
  lib,
  stdenv,
  kernel,
  kernelModuleMakeFlags,
}:

let
  directory = "drivers/usb/usbip";
  tree = "lib/modules/${kernel.modDirVersion}";
in
lib.hiPrio (
  stdenv.mkDerivation {
    pname = "usbip-modules";
    inherit (kernel) version src;
    __structuredAttrs = true;
    strictDeps = true;
    enableParallelBuilding = true;

    # The kernel's source is large, and the rest of it is not read.
    unpackPhase = ''
      runHook preUnpack
      mkdir source
      tar -xf $src -C source --strip-components=1 --wildcards '*/${directory}/*'
      cd source
      runHook postUnpack
    '';

    patches = [
      ../patches/usbip-event-handler.patch
      ../patches/usbip-submit-loop.patch
    ];

    hardeningDisable = [
      "format"
      "pic"
    ];
    nativeBuildInputs = kernel.moduleBuildDependencies;
    makeFlags = kernelModuleMakeFlags ++ [
      "-C"
      "${kernel.dev}/${tree}/build"
    ];
    preBuild = ''
      makeFlags+=("M=$PWD/${directory}")
    '';
    installTargets = [ "modules_install" ];
    installFlags = [
      "DEPMOD=true"
      "INSTALL_MOD_PATH=${placeholder "out"}"
      "INSTALL_MOD_DIR=kernel/${directory}"
    ];

    postInstall = ''
      cd $out/${tree}
      cat ${lib.getOutput "modules" kernel}/${tree}/modules.cer kernel/${directory}/*.cer > modules.cer
      rm kernel/${directory}/*.cer
    '';

    meta = {
      description = "Linux's usbip modules, safe when a device is pulled out";
      license = lib.licenses.gpl2Plus;
      platforms = lib.platforms.linux;
    };
  }
)
