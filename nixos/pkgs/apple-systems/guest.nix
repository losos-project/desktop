# iDroid's own programs inside iOS and iPadOS (docs/apple-systems.md): the
# sound driver, the hooks and the helper that installs apps. They are
# GPL-3.0-or-later like the rest of it, and are built with Apple's Xcode, which
# is not here, so they come out of its release.
{
  lib,
  stdenvNoCC,
  fetchurl,
  unzip,
}:

stdenvNoCC.mkDerivation {
  pname = "apple-systems-guest";
  version = "0.13.0";
  src = fetchurl {
    url = "https://github.com/tiann/iDroid/releases/download/v0.13.0/iDroid-v0.13.0.apk";
    hash = "sha256-Fc5FwWNq3A1pd3tur3SZxC2HbMIK59aJeQ6G2BQH72g=";
  };

  nativeBuildInputs = [ unzip ];
  unpackPhase = ''
    runHook preUnpack
    unzip -q $src 'assets/*'
    runHook postUnpack
  '';
  # Nothing here is Linux's to strip or patch.
  dontFixup = true;
  installPhase = ''
    runHook preInstall
    mkdir $out
    cd assets
    cp -r LICENSE NOTICES.txt audio daemons gamepad hooks-ios $out/
    runHook postInstall
  '';

  meta = {
    description = "iDroid's helpers inside iOS and iPadOS";
    homepage = "https://github.com/tiann/iDroid";
    license = lib.licenses.gpl3Plus;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
