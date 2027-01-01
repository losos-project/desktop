# derisk-connect, the user service that connects to phones with KDE Connect or
# LosOS Connect (docs/phones.md), as a build of its own like the index: derisk
# links only its client, and would take its TLS in otherwise.
{
  lib,
  rustPlatform,
  pkg-config,
  aws-lc,
  # What every build of derisk shares (../derisk.nix).
  build,
}:

rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk-connect";

    cargoBuildFlags = [
      "-p"
      "derisk-connect"
    ];
    cargoTestFlags = [
      "-p"
      "derisk-connect"
    ];

    # For its rustls, as in agent.nix.
    nativeBuildInputs = [ pkg-config ];
    buildInputs = [ aws-lc ];

    # Its unit, calling the binary by its store path.
    postInstall = ''
      install -Dm644 -t $out/lib/systemd/user crates/derisk-connect/data/systemd/user/*
      substituteInPlace $out/lib/systemd/user/derisk-connect.service \
        --replace-fail "ExecStart=derisk-connect" "ExecStart=$out/bin/derisk-connect"
    '';

    meta = {
      description = "derisk's connection to phones, which speaks KDE Connect's protocol";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "derisk-connect";
    };
  }
)
