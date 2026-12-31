# Router: opens a file in the right app, in whichever system on this PC has
# it, and shows each system's files here (nixos/modules/router.nix,
# docs/router.md).
#
# Built from src/losos-router. The systems' own commands, such as
# windows-app-support, are the person's, from the PATH.
{
  lib,
  losos-workspace,
  makeWrapper,
  file,
  libnotify,
  losos-guest-sleep,
  sshfs,
  systemd,
  util-linux,
}:

losos-workspace.member {
  pname = "losos-router";
  version = "0.1.0";

  # Entries, types and choices, and files on their way there and back.
  doCheck = true;

  nativeBuildInputs = [ makeWrapper ];
  # Not fusermount3, which has to be root's and is in /run/wrappers.
  postInstall = ''
    wrapProgram $out/bin/losos-router --prefix PATH : ${
      lib.makeBinPath [
        file
        libnotify
        losos-guest-sleep
        sshfs
        systemd
        util-linux
      ]
    }
  '';

  meta = {
    description = "Open a file in the right app of the right system";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-router";
  };
}
