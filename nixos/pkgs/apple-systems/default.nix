# apple-systems (docs/apple-systems.md): iOS, iPadOS, watchOS, tvOS, HomeView
# and macOS for Apple silicon without a virtual machine, and `ios-app-support`
# and the others like it, which the desktop's apps for them run.
#
# The program itself is src/apple-systems. This gives it what it starts:
# iDroid's kernel program in QEMU's user-mode emulation, its firmware
# installer, its graphics host, a network and a folder of the system's own.
{
  lib,
  losos-workspace,
  makeWrapper,
  callPackage,
  pkgsCross,
  writeShellApplication,
  bubblewrap,
  coreutils,
  curl,
  iproute2,
  libnotify,
  libxkbcommon,
  losos-draws-with-card,
  passt,
  pkg-config,
  qemu-user,
  systemd,
}:

let
  source = callPackage ./source.nix { };
  kernel = pkgsCross.aarch64-multiplatform.callPackage ./kernel.nix { inherit source; };
  firmware = callPackage ./firmware.nix { inherit source; };
  guest = callPackage ./guest.nix { };
  graphics = callPackage ./graphics.nix { inherit source; };

  # QEMU has no way to give a process its own keys for pointer
  # authentication, so the processor it emulates goes without.
  runKernel = writeShellApplication {
    name = "apple-systems-kernel";
    text = ''
      exec ${lib.getExe' qemu-user "qemu-aarch64"} -cpu max,pauth=off ${lib.getExe kernel} "$@"
    '';
  };
in
losos-workspace.member {
  pname = "apple-systems";
  version = "0.1.0";

  # Its statuses, Apple's archive and iDroid's protocols, against made-up
  # ones; nothing of Apple's.
  doCheck = true;

  nativeBuildInputs = [
    makeWrapper
    pkg-config
  ];
  buildInputs = [ libxkbcommon ];
  postInstall = ''
    wrapProgram $out/bin/apple-systems \
      --set APPLE_SYSTEMS_GUEST ${guest} \
      --prefix PATH : ${
        lib.makeBinPath [
          bubblewrap
          coreutils
          curl
          firmware
          graphics
          iproute2
          libnotify
          losos-draws-with-card
          passt
          runKernel
          systemd
        ]
      }
    for system in ios ipados watchos tvos homeview macos-arm64; do
      makeWrapper $out/bin/apple-systems $out/bin/$system-app-support --add-flags $system
    done
  '';

  passthru = {
    inherit
      firmware
      graphics
      guest
      kernel
      runKernel
      source
      ;
  };

  meta = {
    description = "Apple's systems on Linux, from iDroid";
    license = with lib.licenses; [
      agpl3Plus
      gpl3Plus
    ];
    platforms = [ "x86_64-linux" ];
    mainProgram = "apple-systems";
  };
}
