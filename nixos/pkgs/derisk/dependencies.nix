# The crates derisk's programs are made of, compiled once. Each program is a
# build of its own, and without this every one of them compiled its own GPUI,
# wasmtime, zbus and the rest: more than half of what they compiled was a copy.
#
# The source is derisk's with every crate of its workspace emptied, which
# leaves the manifests and Cargo.lock (crane's mkDummySrc). So this is built
# again when those change, and not when only derisk's code does.
#
# Each program's crates are compiled the way that program asks for them
# (programs.nix), one after another into the same target folder, where Cargo
# finds again what two of them ask for alike. They go through the same Cargo
# hooks, with the same profile, flags and libraries as the programs
# themselves, because Cargo compiles a crate again when any of those differ.
{
  lib,
  rustPlatform,
  jq,
  zstd,
  craneLib,
  # What every build of derisk shares (../derisk.nix), and what each of them
  # asks Cargo for.
  build,
  programs,
}:

let
  wanted = lib.attrValues (programs // { derisk = programs.derisk true; });

  # The hooks read these variables. `--no-run` compiles the tests' crates.
  compile =
    program:
    ''
      cargoBuildFlags="${toString program.cargoBuildFlags}" \
      cargoBuildFeatures="${toString (program.buildFeatures or [ ])}" \
        cargoBuildHook
    ''
    + lib.optionalString (program.doCheck or true) ''
      checkFlags= \
      cargoTestFlags="${toString (program.cargoTestFlags or [ ])} --no-run" \
      cargoCheckFeatures="${toString (program.buildFeatures or [ ])}" \
        cargoCheckHook
    '';
in
rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk-dependencies";
    # Not derisk's, which would build this again for every new date.
    version = "0.1.0";
    src = craneLib.mkDummySrc { inherit (build) src; };

    nativeBuildInputs = build.nativeBuildInputs ++ [
      jq
      zstd
    ];

    buildPhase = ''
      runHook preBuild
      # cargoInstallHook's, which looks for programs to install.
      postBuildHooks=()
      ${lib.concatMapStrings compile wanted}
      runHook postBuild
    '';
    doCheck = false;

    # The emptied crates go, and the programs made of them, which lie beside
    # `build`: Cargo tells a changed file by its time, and every file from the
    # store has the same one, so it would take them for derisk's own. One that is
    # left would be installed in place of a program, hence the last check.
    installPhase = ''
      runHook preInstall
      cargo metadata --offline --no-deps --format-version 1 \
        | jq -er '.packages[].name' > members
      while read -r member; do
        find target -depth -type d -path "*/build/$member" -exec rm -r {} +
      done < members
      find target -maxdepth 3 -type f -path '*/release/*' -delete
      if find target -name '*derisk*' | grep .; then
        echo "these are left of derisk's emptied crates" >&2
        exit 1
      fi
      mkdir $out
      tar --sort=name --mtime=@1 --owner=0 --group=0 --numeric-owner -c target \
        | zstd -T$NIX_BUILD_CORES -o $out/target.tar.zst
      runHook postInstall
    '';
    dontFixup = true;

    meta = {
      description = "The crates derisk's programs are built from, compiled";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
    };
  }
)
