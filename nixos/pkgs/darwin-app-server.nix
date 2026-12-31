# darwin-app-server, which runs inside PureDarwin, lists its apps to this PC
# and starts them (docs/macos-apps.md#puredarwin). Built from
# src/puredarwin-apps, whose other program is this PC's half
# (puredarwin-apps.nix), with only the crates the two need.
{
  lib,
  callPackage,
  runCommand,
  rustPlatform,
}:

let
  part = import ./workspace-part.nix { inherit lib runCommand; } (
    path:
    lib.elem path [
      "src/app-windows/entries"
      "src/app-windows/files"
      "src/app-windows/machine"
      "src/app-windows/protocol"
      "src/app-windows/server-core"
      "src/puredarwin-apps"
    ]
  );
in
callPackage ./darwin-rust.nix { } {
  pname = "darwin-app-server";
  version = "0.1.0";
  inherit (part) src;

  bin = "darwin-app-server";
  cargoDeps = rustPlatform.importCargoLock { lockFile = part.cargoLock; };
  cargoArgs = [
    "-p"
    "puredarwin-apps"
  ];

  meta = {
    description = "Lists and starts PureDarwin's apps for the PC it runs on";
    license = lib.licenses.agpl3Plus;
  };
}
