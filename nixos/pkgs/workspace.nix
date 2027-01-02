# The Rust programs under src/ as one Cargo workspace (the Cargo.toml and
# Cargo.lock at the root), built with crane: the dependencies in one
# derivation, and each program on top of it. Without this, every program
# compiled its own copy of tokio, rustls, zbus and the rest.
#
# Danube, plugins/, proxy/ and tools/ are left out (workspace-part.nix): CI
# builds the browser against Arch's WebKit (src/danube/flatpak), plugins are
# WebAssembly (lososd-plugins.nix), and only CI runs tools/. What asks the
# security keys for Danube is here, as it runs outside its Flatpak.
#
#   losos-workspace.member { pname = "losos-netd"; ... }
#
# builds one member, with the arguments of crane's buildPackage, from its own
# source and that of the members it uses (workspace-source.nix). A change to
# one program rebuilds that program and those that use it.
{ pkgs, crane }:
let
  inherit (pkgs) lib;

  # crane links with mold like the rest of this overlay (default.nix).
  craneLib = (import crane { inherit pkgs; }).overrideScope (
    _: _: {
      stdenvSelector = p: p.stdenvAdapters.useMoldLinker p.stdenv;
    }
  );

  part = import ./workspace-part.nix { inherit (pkgs) lib runCommand; } (
    path:
    lib.elem path [
      "src/danube/crates/danube-keys"
      "src/danube/crates/danube-webauthn"
    ]
    || !lib.any (folder: lib.hasPrefix folder path) [
      "plugins/"
      "proxy"
      "src/danube/"
      "tools/"
    ]
  );

  hashes = import ./workspace-hashes.nix { inherit lib; };

  common = {
    # crane reads these while Nix evaluates, when the part's `src` is not
    # built yet: the crates to vendor, and the root manifest. The vendored
    # crates are all a build can use, so --offline holds it to Cargo.lock;
    # --locked cannot, as Cargo tidies the part's lock (workspace-part.nix).
    cargoVendorDir = craneLib.vendorCargoDeps {
      inherit (part) cargoLock;
      inherit (hashes) outputHashes;
    };
    inherit (part) cargoToml;
    version = "0.1.0";
    strictDeps = true;
    # app-windows' Wayland client links libxkbcommon, and danube-keys libudev.
    nativeBuildInputs = [ pkgs.pkg-config ];
    buildInputs = [
      pkgs.libxkbcommon
      pkgs.udev
    ];
    cargoExtraArgs = "--offline";
    # One job, as for most Cargo builds in this overlay (default.nix): the
    # builds and the tests can saturate all cores and OOM the host.
    env = {
      CARGO_BUILD_JOBS = "1";
      RUST_TEST_THREADS = "1";
      NIX_BUILD_CORES = "1";
    };
  };

  # The packages `member` builds: all but the ones for Windows and macOS, and
  # the libraries, which are built with the programs that use them.
  names = map (m: (lib.importTOML (../.. + "/${m}/Cargo.toml")).package.name) part.members;
  others = [
    "app-server-core"
    "app-support-common"
    "app-windows-entries"
    "app-windows-ffmpeg"
    "app-windows-files"
    "app-windows-machine"
    "app-windows-protocol"
    "danube-webauthn"
    "losos-asking"
    "losos-device-calls"
    "losos-machine-leases"
    "losos-package-kinds"
    "losos-windows-calls"
    "losos-windows-installer"
    "macos-app-server"
    "macos-calls"
    "windows-app-server"
    "windows-card-protocol"
    "windows-card-renderer"
    "windows-card-server"
    "windows-card-shared-memory"
    "windows-card-system"
    "windows-console"
  ];
  programs =
    assert lib.assertMsg (lib.all (
      n: lib.elem n names
    ) others) "workspace.nix: `others` names a package that is not in the workspace";
    lib.subtractLists others names;

  # Every member's manifest, with empty targets in place of its code.
  dummies = craneLib.mkDummySrc {
    src = part.files;
    inherit (part) cargoLock;
    extraDummyScript = ''
      cp ${
        craneLib.writeTOML "Cargo.toml" (craneLib.cleanCargoToml { inherit (part) cargoToml; })
      } $out/Cargo.toml
    '';
  };

  sourceOf = import ./workspace-source.nix {
    inherit (pkgs) lib runCommand;
    inherit part dummies;
  };

  # The packages that arguments for Cargo name with `-p`.
  named =
    arguments:
    let
      words = lib.splitString " " arguments;
    in
    map (pair: pair.snd) (lib.filter (pair: pair.fst == "-p") (lib.zipLists words (lib.drop 1 words)));

  # The dependencies, compiled the way each program asks for them: Cargo
  # picks their features and their kind of LTO from the packages it is given,
  # so one build of the whole workspace would match none of the programs.
  # What two programs ask for alike is still compiled once.
  cargoArtifacts = craneLib.buildDepsOnly (
    common
    // {
      pname = "losos-workspace";
      buildPhaseCargoCommand = lib.concatMapStringsSep "\n" (
        p: "cargoWithProfile build --offline -p ${p}"
      ) programs;
      checkPhaseCargoCommand = lib.concatMapStringsSep "\n" (
        p: "cargoWithProfile test --offline --no-run -p ${p}"
      ) programs;
      dummySrc = dummies;
    }
  );
in
{
  # For the members that do not go through crane: those built for Windows,
  # which rustPlatform cross-compiles from the same source and lock.
  inherit
    craneLib
    cargoArtifacts
    sourceOf
    ;
  inherit (hashes) commonHash;
  cargoLock = {
    lockFile = part.cargoLock;
    outputHashes = {
      "losos-edge-path-0.1.0" = hashes.edgePathHash;
      "losos-libvirt-0.1.0" = hashes.commonHash;
    };
  };

  # One program of the workspace, tested when it is built.
  member =
    args:
    let
      cargoExtraArgs = args.cargoExtraArgs or "--offline -p ${args.pname}";
    in
    craneLib.buildPackage (
      common
      // {
        inherit cargoArtifacts;
        src = sourceOf (named cargoExtraArgs ++ named (args.cargoTestExtraArgs or ""));
        doCheck = true;
        inherit cargoExtraArgs;
      }
      // args
    );
}
