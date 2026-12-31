# Mesa for a machine template (guest/common/display.nix): the drivers that a
# machine can use, which are the ones that draw on the processor and the ones
# for virtio's card. The rest is for cards that no template is given.
#
# These are the files of the host's own build, so nothing is compiled a second
# time. LLVM comes along as the one library these drivers load: its package
# holds the static ones too, twice the size of all the rest.
{
  lib,
  runCommand,
  mesa,
}:

let
  llvm = lib.getLib mesa.llvmPackages.libllvm;

  # A copy has the name of what it is a copy of, so that its path is as long
  # and can take the other's place inside a program.
  nameOf = path: builtins.unsafeDiscardStringContext (builtins.substring 33 (-1) (baseNameOf path));

  library = runCommand (nameOf llvm) { disallowedReferences = [ llvm ]; } ''
    mkdir -p $out/lib
    cp -P ${llvm}/lib/libLLVM*.so* $out/lib
    chmod -R u+w $out
    find $out -type f -exec sed -i "s|${llvm}|$out|g" {} +
  '';
in
runCommand (nameOf mesa)
  {
    disallowedReferences = [
      llvm
      mesa
    ];
    inherit (mesa) meta;
  }
  ''
    mkdir -p $out/lib/dri $out/share/vulkan/icd.d
    cp -P ${mesa}/lib/lib{gallium,EGL_mesa,GLX_mesa,vulkan_lvp,vulkan_virtio}* $out/lib
    cp -P ${mesa}/lib/dri/{libdril,swrast,kms_swrast,virtio_gpu}_dri.so $out/lib/dri
    cp -r ${mesa}/lib/gbm $out/lib
    cp -r ${mesa}/share/{drirc.d,glvnd} $out/share
    cp ${mesa}/share/vulkan/icd.d/{lvp,virtio}_icd.* $out/share/vulkan/icd.d
    chmod -R u+w $out
    find $out -type f -exec sed -i "s|${mesa}|$out|g; s|${llvm}|${library}|g" {} +
  ''
