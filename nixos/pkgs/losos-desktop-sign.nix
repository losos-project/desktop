# losos-desktop-sign: post-build Secure Boot signing CLI for UKIs, installer
# ISOs, and disk images (tools/secure-boot/losos-desktop-sign.ts). Compiled
# into a single executable with Bun so CI and local runs need no Bun at
# runtime, with openssl, sbsigntool, xorriso, and mtools wrapped on PATH.
{
  lib,
  stdenvNoCC,
  bun,
  makeWrapper,
  mtools,
  openssl,
  sbsigntool,
  xorriso,
}:

stdenvNoCC.mkDerivation {
  pname = "losos-desktop-sign";
  version = "0.1.0";

  src = ../../tools/secure-boot;

  nativeBuildInputs = [
    bun
    makeWrapper
  ];

  dontConfigure = true;

  buildPhase = ''
    export HOME=$TMPDIR
    bun build --compile losos-desktop-sign.ts --outfile losos-desktop-sign
  '';

  installPhase = ''
    install -Dm755 losos-desktop-sign $out/bin/losos-desktop-sign
    wrapProgram $out/bin/losos-desktop-sign \
      --prefix PATH : ${
        lib.makeBinPath [
          mtools
          openssl
          sbsigntool
          xorriso
        ]
      }
  '';

  meta = {
    description = "Post-build Secure Boot signing CLI for LosOS Desktop artifacts";
    license = lib.licenses.mit;
    mainProgram = "losos-desktop-sign";
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
    ];
  };
}
