# derisk-index, the user service that indexes the names and text of the
# files under home for the palette (docs/index.md), as a build of its own
# like the terminal: derisk links only its client, and a build of both
# would unify their features and link the search engine into derisk too.
{
  lib,
  rustPlatform,
  # What every build of derisk shares (../derisk.nix).
  build,
}:

rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk-index";

    cargoBuildFlags = [
      "-p"
      "derisk-index"
    ];
    cargoTestFlags = [
      "-p"
      "derisk-index"
    ];

    # derisk-index.socket and derisk-index.service, calling the binary by
    # its store path.
    postInstall = ''
      install -Dm644 -t $out/lib/systemd/user crates/derisk-index/data/systemd/user/*
      substituteInPlace $out/lib/systemd/user/derisk-index.service \
        --replace-fail "ExecStart=derisk-index" "ExecStart=$out/bin/derisk-index"
    '';

    meta = {
      description = "derisk's file index: the names and text of the files under home, for the command palette";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-index";
    };
  }
)
