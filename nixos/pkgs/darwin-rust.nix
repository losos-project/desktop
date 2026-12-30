# Rust programs for PureDarwin, built here on Linux (puredarwin-addition.nix):
# rustPlatform.buildRustPackage for x86_64-apple-darwin, which nixpkgs
# compiles for only on a Mac.
#
# Nothing of Apple's is needed. Rust's standard library is compiled along
# with the program, from the sources nixpkgs' rustc comes with. LLVM's linker
# writes the Mach-O file. It leaves every name the program does not define to
# be found when it starts, in the one library a Darwin program always has,
# libSystem, for which a stub of a few lines stands in.
{
  lib,
  llvmPackages,
  runCommand,
  rustPlatform,
  symlinkJoin,
  writeText,
}:

let
  target = "x86_64-apple-darwin";

  stub = writeText "libSystem.tbd" ''
    --- !tapi-tbd
    tbd-version: 4
    targets: [ x86_64-macos ]
    install-name: '/usr/lib/libSystem.B.dylib'
    current-version: 1
    compatibility-version: 1
    exports:
      - targets: [ x86_64-macos ]
        symbols: [ dyld_stub_binder ]
    ...
  '';
  # Rust also asks for these by name; on Darwin they are libSystem too.
  sdk = runCommand "darwin-stub-sdk" { } ''
    for name in System c m iconv; do
      install -D -m 444 ${stub} "$out/usr/lib/lib$name.tbd"
    done
  '';
in

# `cargoDeps` is the program's own crates, vendored, and `registry` the folder
# in it that has crates.io's; the standard library's are put beside them.
{
  cargoDeps,
  bin,
  registry ? ".",
  cargoArgs ? [ ],
  ...
}@args:
rustPlatform.buildRustPackage (
  removeAttrs args [
    "bin"
    "registry"
    "cargoArgs"
  ]
  // {
    cargoDeps = symlinkJoin {
      # What importCargoLock's own configuration calls it.
      name = "cargo-vendor-dir";
      paths = [
        cargoDeps
        (runCommand "rust-std-vendor" { } ''
          mkdir -p "$out/${registry}"
          cp -r ${rustPlatform.rustLibSrc}/vendor/. "$out/${registry}"
        '')
      ];
    };

    env = {
      # Building the standard library is still behind a flag of nightly's.
      RUSTC_BOOTSTRAP = "1";
      __CARGO_TESTS_ONLY_SRC_ROOT = "${rustPlatform.rustLibSrc}";
      MACOSX_DEPLOYMENT_TARGET = "13.0";
      SDKROOT = "${sdk}";
      CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER = "${llvmPackages.lld}/bin/lld";
      CARGO_TARGET_X86_64_APPLE_DARWIN_RUSTFLAGS = toString [
        "-Clinker-flavor=ld64.lld"
        "-Clink-arg=-undefined"
        "-Clink-arg=dynamic_lookup"
      ];
      # By LLVM below: rustc runs a tool of Apple's for it.
      CARGO_PROFILE_RELEASE_STRIP = "none";
    };

    buildPhase = ''
      runHook preBuild
      cargo build --offline --release --target ${target} \
        -Zbuild-std=std,panic_abort,panic_unwind --bin ${bin} ${lib.escapeShellArgs cargoArgs}
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      install -D "target/${target}/release/${bin}" "$out/bin/${bin}"
      ${llvmPackages.llvm}/bin/llvm-strip "$out/bin/${bin}"
      runHook postInstall
    '';
    # It puts the list of crates into Linux programs only.
    auditable = false;
    # They run on Darwin only.
    doCheck = false;
    dontFixup = true;
  }
)
