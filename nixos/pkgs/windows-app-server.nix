# windows-app-server, the app server that runs inside Windows
# (docs/app-windows.md, docs/windows-apps.md): built here for Windows, since
# Windows can only run it. It is a plain .exe with nothing else to install:
# Windows ships the Direct3D, Media Foundation and shell libraries it uses.
#
# Called through pkgsCross.mingwW64, as losos-windows-installer.nix is, and
# linked by mingw's GNU ld, not mold, which writes only ELF. Built from
# src/app-windows, a cargo workspace whose Cargo.lock pins every crate with
# its SHA-256.
{
  lib,
  rustPlatform,
  windows,
}:

rustPlatform.buildRustPackage {
  pname = "windows-app-server";
  version = "0.1.0";

  src = ../../src/app-windows;

  cargoLock.lockFile = ../../src/app-windows/Cargo.lock;

  cargoBuildFlags = [
    "-p"
    "windows-app-server"
  ];

  # mingw-w64's threads, which Rust's standard library links on Windows.
  buildInputs = [ windows.pthreads ];

  # The program runs only on Windows; its plain tables and arithmetic are
  # tested on every push by the app-windows workflow, natively.
  doCheck = false;

  meta = {
    description = "Windows' app server for app windows: each window as a stream";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.windows;
    mainProgram = "windows-app-server.exe";
  };
}
