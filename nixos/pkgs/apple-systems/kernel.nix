# ikernel, the program that answers an Apple system's calls to its kernel with
# Linux's (docs/apple-systems.md). It is always arm64, as the systems are: a PC
# runs it in QEMU's user-mode emulation.
{
  lib,
  stdenv,
  cmake,
  ninja,
  removeReferencesTo,
  source,
}:

stdenv.mkDerivation {
  pname = "apple-systems-kernel";
  version = "0.13.0";
  src = source;

  nativeBuildInputs = [
    cmake
    ninja
    removeReferencesTo
  ];
  buildInputs = [ stdenv.cc.libc.static ];

  # It is entered from code that has no stack protector, and it leaves the low
  # 4 GB, where the systems have no address, to itself: so it is not a PIE.
  hardeningDisable = [ "all" ];
  cmakeFlags = [ (lib.cmakeFeature "CMAKE_EXE_LINKER_FLAGS" "-static") ];

  installPhase = ''
    runHook preInstall
    install -D ikernel $out/bin/ikernel
    runHook postInstall
  '';

  # The static C library names its own folder, which nothing here opens, and
  # which would put an arm64 copy of it in the image.
  postFixup = ''
    remove-references-to -t ${stdenv.cc.libc} $out/bin/ikernel
  '';
  disallowedReferences = [ stdenv.cc.libc ];

  meta = {
    description = "Runs the programs of Apple's arm64 systems on Linux";
    homepage = "https://github.com/tiann/iDroid";
    license = lib.licenses.gpl3Plus;
    platforms = [ "aarch64-linux" ];
    mainProgram = "ikernel";
  };
}
