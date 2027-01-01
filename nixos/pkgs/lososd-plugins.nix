# The plugins in plugins/, each as the WebAssembly component that lososd's
# plugin host loads (docs/lososd-plugins.md): $out/<name>.wasm. Each one's
# manifest is its module's to write, because the paths in it are the system's.
{
  lib,
  lld,
  losos-workspace,
  runCommand,
  rustPlatform,
  wasm-tools,
}:
let
  part = import ./workspace-part.nix { inherit lib runCommand; } (lib.hasPrefix "plugins/");
in
rustPlatform.buildRustPackage {
  pname = "lososd-plugins";
  version = "0.1.0";
  inherit (part) src;
  cargoLock = {
    lockFile = part.cargoLock;
    outputHashes."losos-plugin-0.1.0" = losos-workspace.commonHash;
  };
  # nixpkgs' rustc has wasm32's standard library, and links it with the lld on
  # PATH.
  nativeBuildInputs = [
    lld
    wasm-tools
  ];

  buildPhase = ''
    runHook preBuild
    cargo build --offline --release --target wasm32-unknown-unknown
    runHook postBuild
  '';
  # What a plugin decides is tried on this machine, with no host around it.
  checkPhase = ''
    runHook preCheck
    cargo test --offline
    runHook postCheck
  '';
  # Cargo writes a crate's name with underscores, a plugin's has dashes.
  installPhase = ''
    runHook preInstall
    mkdir $out
    for module in target/wasm32-unknown-unknown/release/*.wasm; do
      name=$(basename "$module" .wasm)
      wasm-tools component new "$module" -o "$out/''${name//_/-}.wasm"
    done
    runHook postInstall
  '';

  meta = {
    description = "LosOS Desktop's plugins for lososd's plugin host";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
  };
}
