# windows-app-server, the app server that runs inside Windows
# (docs/app-windows.md, docs/windows-apps.md): built here for Windows, since
# Windows can only run it. Windows ships the capture and UI Automation
# libraries it uses, and the H.264 encoder (OpenH264, BSD licensed) is
# compiled in from its source. Its C++ runtime is a few mingw DLLs, which
# the build puts in bin/ beside the .exe and the image carries along.
#
# Called through pkgsCross.mingw-msvcrt-x86_64, as losos-windows-installer.nix
# is, and linked by mingw's GNU ld, not mold, which writes only ELF. Built from
# src/app-windows, a member of the root workspace, whose Cargo.lock pins every
# crate with its SHA-256.
{
  lib,
  stdenv,
  nasm,
  losos-workspace,
  rustPlatform,
  windows,
}:

rustPlatform.buildRustPackage {
  pname = "windows-app-server";
  version = "0.1.0";

  src = losos-workspace.sourceOf [ "windows-app-server" ];

  inherit (losos-workspace) cargoLock;

  cargoBuildFlags = [
    "-p"
    "windows-app-server"
  ];

  # OpenH264's own assembly, which makes its encoder several times faster.
  nativeBuildInputs = [
    nasm
    stdenv.cc.bintools
  ];

  # mingw-w64's threads, which Rust's standard library links on Windows.
  buildInputs = [ windows.pthreads ];

  # The program runs only on Windows; its plain tables and arithmetic are
  # tested on every push by the app-windows workflow, natively.
  doCheck = false;

  # IMAGE_SUBSYSTEM_WINDOWS_GUI: no console when the scheduled task starts it.
  postInstall = ''
    ${stdenv.cc.bintools}/bin/${stdenv.cc.bintools.targetPrefix}objdump -p \
      "$out/bin/windows-app-server.exe" | grep -F "(Windows GUI)"
  '';

  meta = {
    description = "Windows' app server for app windows: each window as a stream";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.windows;
    mainProgram = "windows-app-server.exe";
  };
}
