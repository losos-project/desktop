# The Rust programs under src/ as one Cargo workspace (the Cargo.toml and
# Cargo.lock at the root), built with crane: every dependency once, in one
# derivation, and each program on top of it. Without this, 21 programs each
# compiled their own copy of tokio, rustls, zbus and the rest.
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

  root = ../..;
  members = (builtins.fromTOML (builtins.readFile (root + "/Cargo.toml"))).workspace.members;

  # The manifests, the lock and the members. A local `cargo build` leaves
  # target/ beside the sources; it is gitignored, but a path source would
  # still copy all of it into the store.
  src = lib.fileset.toSource {
    inherit root;
    fileset = lib.fileset.difference (lib.fileset.unions (
      [
        (root + "/Cargo.toml")
        (root + "/Cargo.lock")
      ]
      ++ map (m: root + "/${m}") members
    )) (lib.fileset.unions (map (m: lib.fileset.maybeMissing (root + "/${m}/target")) members));
  };

  # LosOS's edge path rule (src/losos-netd/src/edge.rs), from git.
  edgePathHash = "sha256-cDHVnD8JdAODLlzhR/4l3OEFtY6VawyEH52spAhrhS8=";

  # Two revisions of losos-project/common: the report core and libvirt's
  # protocol crate (losos-libvirt).
  reportHash = "sha256-LG0iJ4VZ+5qu+gxwK3XLqTG8vw+Tx10yD+LinYV6dTc=";
  libvirtHash = "sha256-DUD875xe6phpxj6utKl48zpVWDfM2re8aBIm5D3zZgU=";

  common = {
    inherit src;
    version = "0.1.0";
    strictDeps = true;
    # app-windows' Wayland client links libxkbcommon.
    nativeBuildInputs = [ pkgs.pkg-config ];
    buildInputs = [ pkgs.libxkbcommon ];
    cargoExtraArgs = "--locked";
    outputHashes."git+https://github.com/dasmatus/losos?rev=e9e0c30ff1123ba114eb43c0f6a4ec4ac33a658b#e9e0c30ff1123ba114eb43c0f6a4ec4ac33a658b" =
      edgePathHash;
    # The report core (src/losos-report), from losos-project/common.
    outputHashes."git+https://github.com/losos-project/common?rev=74d747f0f32f29462072b59824dfc35a1f48d7d1#74d747f0f32f29462072b59824dfc35a1f48d7d1" =
      reportHash;
    # libvirt's own protocol, from the code LosOS and Desktop share
    # (src/losos-machine).
    outputHashes."git+https://github.com/losos-project/common?rev=7c03dbd#7c03dbd398ed3036b45ea70c99f1fe6880c640c1" =
      libvirtHash;
    # One job, as for every Cargo build in this overlay (default.nix): the
    # builds and the tests can saturate all cores and OOM the host.
    # A member built with -p would unify its dependencies' features by itself
    # and recompile them; the workspace's unification matches the shared build.
    env = {
      CARGO_RESOLVER_FEATURE_UNIFICATION = "workspace";
      CARGO_BUILD_JOBS = "1";
      RUST_TEST_THREADS = "1";
      NIX_BUILD_CORES = "1";
    };
  };

  cargoArtifacts = craneLib.buildDepsOnly (
    common
    // {
      pname = "losos-workspace";
      cargoExtraArgs = "--locked --workspace";
    }
  );
in
{
  # For the members that do not go through crane: those built for Windows,
  # which rustPlatform cross-compiles from the same source and lock.
  inherit craneLib cargoArtifacts src;
  cargoLock = {
    lockFile = root + "/Cargo.lock";
    outputHashes = {
      "losos-edge-path-0.1.0" = edgePathHash;
      "losos-report-core-0.1.0" = reportHash;
      "losos-libvirt-0.1.0" = libvirtHash;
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
        inherit cargoArtifacts;
        doCheck = true;
        cargoExtraArgs = "--locked -p ${args.pname}";
      }
      // args
    );
}
