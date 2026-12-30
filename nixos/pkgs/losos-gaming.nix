# Picks the graphics card the gaming machine gets, moves it to vfio-pci at
# boot, and defines that machine (Windows, or Ubuntu for Fortnite) (nixos/modules/gaming.nix,
# docs/gaming-machine.md).
#
# Built from src/losos-gaming. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
  makeWrapper,
  curl,
  xorriso,
  coreutils,
  qemu-utils,
}:

losos-workspace.member {
  pname = "losos-gaming";
  version = "0.1.0";

  # Which cards can go and the machine's definition, from a made-up sysfs;
  # no devices or root needed.
  doCheck = true;

  # `create --linux` downloads Ubuntu's cloud image, checks its hash,
  # makes it larger, and makes the provisioning CD.
  nativeBuildInputs = [ makeWrapper ];
  postInstall = ''
    wrapProgram $out/bin/losos-gaming --prefix PATH : ${
      lib.makeBinPath [
        curl
        xorriso
        coreutils
        qemu-utils
      ]
    }
  '';

  meta = {
    description = "Give a Windows or Ubuntu gaming machine a graphics card of its own";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-gaming";
  };
}
