# How the overlay (default.nix) calls the packages this repository builds
# itself: linked with mold, and with a fixed number of Cargo jobs.
final:
let
  # What this overlay builds itself links with mold too, Rust and C alike:
  # callWithMold hands a package nixpkgs' stdenv and a rustPlatform on it,
  # both through useMoldLinker, so buildRustPackage's cc, which rustc links
  # with, carries -fuse-ld=mold. Only the arguments a package
  # asks for are passed, so a new one needs nothing beyond being called
  # through here. Nothing else in nixpkgs is touched, so it all still
  # substitutes from cache.nixos.org.
  moldStdenv = final.stdenvAdapters.useMoldLinker final.stdenv;
  rustPlatformMold =
    jobs:
    let
      rp = final.makeRustPlatform {
        inherit (final) rustc cargo;
        stdenv = moldStdenv;
      };
      # Every Cargo build runs `jobs` jobs, whatever the package asks for.
      # nixpkgs' hooks pass NIX_BUILD_CORES to cargo as -j, which wins over
      # CARGO_BUILD_JOBS, so both are set. Tests run one at a time.
      setCargoJobs =
        args:
        let
          env =
            (args.cargoEnv or { })
            // (args.env or { })
            // {
              CARGO_BUILD_JOBS = toString jobs;
              RUST_TEST_THREADS = "1";
              NIX_BUILD_CORES = toString jobs;
            };
        in
        builtins.removeAttrs args [ "cargoEnv" ]
        // {
          inherit env;
          dontUseCargoParallelTests = true;
        };
    in
    rp
    // {
      buildRustPackage =
        args:
        rp.buildRustPackage (
          if builtins.isFunction args then finalAttrs: setCargoJobs (args finalAttrs) else setCargoJobs args
        );
    };
in
rec {
  callWithJobs =
    jobs:
    final.lib.callPackageWith (
      final
      // {
        stdenv = moldStdenv;
        rustPlatform = rustPlatformMold jobs;
      }
    );
  # One job, because Rust builds on every core can run the host out of memory.
  callWithMold = callWithJobs 1;
}
