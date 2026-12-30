# iDroid's own programs inside the systems (docs/apple-systems.md): the sound
# driver, the hooks, the helper that installs apps and the systems' half of the
# graphics host. They are GPL-3.0-or-later like the rest of it, and are built
# with Apple's Xcode, which is not here, so they come out of its release.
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
    cp -r LICENSE NOTICES.txt audio audio-mac daemons daemons-mac daemons-tv \
      gamepad gpu-mac gpu-watch hooks-ios hooks-tvos $out/
    runHook postInstall
  '';

  meta = {
    description = "iDroid's helpers inside Apple's systems";
    homepage = "https://github.com/tiann/iDroid";
    license = lib.licenses.gpl3Plus;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
