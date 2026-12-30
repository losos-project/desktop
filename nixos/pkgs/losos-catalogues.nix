# losos-catalogues: the lists of apps for the Android, Windows and macOS
# guests, their searches, and an app's way into its guest, for the Store
# (docs/store.md, "Apps for other systems").
#
# Built from src/losos-catalogues. The guests' own commands,
# android-app-support and the like, are the system's, from the PATH.
{
  lib,
  losos-workspace,
  makeWrapper,
  openssl,
  sqlite,
  unzip,
  zip,
}:

losos-workspace.member {
  pname = "losos-catalogues";
  version = "0.1.0";

  # How answers are read and signatures checked; nothing goes online.
  doCheck = true;
  nativeCheckInputs = [
    openssl
    unzip
    zip
  ];

  nativeBuildInputs = [ makeWrapper ];
  postInstall = ''
    wrapProgram $out/bin/losos-catalogues --prefix PATH : ${
      lib.makeBinPath [
        openssl
        sqlite
        unzip
      ]
    }
  '';

  meta = {
    description = "Apps for the Android, Windows and macOS guests, for the Store";
    # src/play is ported from Aurora OSS's gplayapi.
    license = [
      lib.licenses.agpl3Plus
      lib.licenses.gpl3Plus
    ];
    platforms = lib.platforms.linux;
    mainProgram = "losos-catalogues";
  };
}
