# windows-card-server, which runs in Windows and takes programs' commands and
# memory to the PC (docs/windows-graphics.md). Called through pkgsCross, as
# windows-app-server.nix is, and linked with nothing but Windows' own DLLs, as
# it runs as SYSTEM.
{
  lib,
  stdenv,
  losos-workspace,
  rustPlatform,
  windows,
}:

rustPlatform.buildRustPackage {
  pname = "windows-card-server";
  version = "0.1.0";

  src = losos-workspace.sourceOf [ "windows-card-server" ];
  inherit (losos-workspace) cargoLock;

  cargoBuildFlags = [
    "-p"
    "windows-card-server"
  ];

  nativeBuildInputs = [ stdenv.cc.bintools ];
  # mingw-w64's threads, which Rust's standard library links on Windows.
  buildInputs = [ windows.pthreads ];
  env = {
    RUSTFLAGS = "-C target-feature=+crt-static";
    NIX_LDFLAGS = "-L${lib.getLib windows.mcfgthreads}/lib";
  };
  preConfigure = ''
    export NIX_CFLAGS_LINK="$NIX_CFLAGS_LINK -static"
  '';

  # It runs only on Windows. What it decides is tested in the app-windows
  # workflow, natively.
  doCheck = false;

  # No console when the scheduled task starts it, and no mingw DLLs.
  postInstall = ''
    headers=$(${stdenv.cc.bintools}/bin/${stdenv.cc.bintools.targetPrefix}objdump -p \
      "$out/bin/windows-card-server.exe")
    grep -F "(Windows GUI)" <<< "$headers"
    ! grep "DLL Name" <<< "$headers" | grep -iE "mcfgthread|libgcc|libstdc|winpthread"
  '';

  meta = {
    description = "Takes Windows programs' graphics commands to the PC's card";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.windows;
    mainProgram = "windows-card-server.exe";
  };
}
