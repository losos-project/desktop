# The Rust programs under src/ as one Cargo workspace (the Cargo.toml and
# Cargo.lock at the root), built with crane: the dependencies in one
# derivation, and each program on top of it. Without this, every program
# compiled its own copy of tokio, rustls, zbus and the rest.
#
# Danube, proxy/ and tools/ are left out (workspace-part.nix): GPUI and its
# crates would otherwise be fetched for every program, and only CI runs tools/.
#
#   losos-workspace.member { pname = "losos-netd"; ... }
#
# builds one member, with the arguments of crane's buildPackage. A change
# to one program rebuilds the programs, not the dependencies.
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
    path: path != "proxy" && !lib.hasPrefix "tools/" path && !lib.hasPrefix "src/danube/" path
  );
  inherit (part) src;

  # LosOS's edge path rule (src/losos-netd/src/edge.rs), from git.
  edgePathHash = "sha256-cDHVnD8JdAODLlzhR/4l3OEFtY6VawyEH52spAhrhS8=";

  # Two revisions of losos-project/common: the report core, and the machines
  # with libvirt's protocol (losos-machines, losos-libvirt).
  reportHash = "sha256-LG0iJ4VZ+5qu+gxwK3XLqTG8vw+Tx10yD+LinYV6dTc=";
  machinesHash = "sha256-Q1s87GVj8XPr85LeRNGd8Pvhh5hyUBx6TNAYUftyDik=";

  outputHashes = {
    "git+https://github.com/dasmatus/losos?rev=e9e0c30ff1123ba114eb43c0f6a4ec4ac33a658b#e9e0c30ff1123ba114eb43c0f6a4ec4ac33a658b" =
      edgePathHash;
    # The report core (src/losos-report), from losos-project/common.
    "git+https://github.com/losos-project/common?rev=74d747f0f32f29462072b59824dfc35a1f48d7d1#74d747f0f32f29462072b59824dfc35a1f48d7d1" =
      reportHash;
    # The machines and libvirt's own protocol, from the code LosOS and
    # Desktop share.
    "git+https://github.com/losos-project/common?rev=da1b86e07cec90475145199700ec552d6047d2f1#da1b86e07cec90475145199700ec552d6047d2f1" =
      machinesHash;
  };

  common = {
    # crane reads these while Nix evaluates, when the part's `src` is not
    # built yet: the crates to vendor, and the root manifest. The vendored
    # crates are all a build can use, so --offline holds it to Cargo.lock;
    # --locked cannot, as Cargo tidies the part's lock (workspace-part.nix).
    cargoVendorDir = craneLib.vendorCargoDeps {
      inherit (part) cargoLock;
      inherit outputHashes;
    };
    inherit (part) cargoToml;
    version = "0.1.0";
    strictDeps = true;
    # app-windows' Wayland client links libxkbcommon.
    nativeBuildInputs = [ pkgs.pkg-config ];
    buildInputs = [ pkgs.libxkbcommon ];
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
    "app-windows-entries"
    "app-windows-protocol"
    "losos-windows-installer"
    "macos-app-server"
    "windows-app-server"
    "windows-console"
  ];
  programs =
    assert lib.assertMsg (lib.all (
      n: lib.elem n names
    ) others) "workspace.nix: `others` names a package that is not in the workspace";
    lib.subtractLists others names;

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
      dummySrc = craneLib.mkDummySrc {
        src = part.files;
        inherit (part) cargoLock;
        extraDummyScript = ''
          cp ${
            craneLib.writeTOML "Cargo.toml" (craneLib.cleanCargoToml { inherit (part) cargoToml; })
          } $out/Cargo.toml
        '';
      };
    }
  );
in
{
  # For the members that do not go through crane: those built for Windows,
  # which rustPlatform cross-compiles from the same source and lock.
  inherit craneLib cargoArtifacts src;
  cargoLock = {
    lockFile = part.cargoLock;
    outputHashes = {
      "losos-edge-path-0.1.0" = edgePathHash;
      "losos-report-core-0.1.0" = reportHash;
      "losos-libvirt-0.1.0" = machinesHash;
    };
    # The installer's install core (losos-project/common, pinned by rev) has
    # no hash here; crane fetches it by its locked rev, and so does this.
    allowBuiltinFetchGit = true;
  };

  # One program of the workspace, tested when it is built.
  member =
    args:
    craneLib.buildPackage (
      common
      // {
        inherit cargoArtifacts src;
        doCheck = true;
        cargoExtraArgs = "--offline -p ${args.pname}";
      }
      // args
    );
}
