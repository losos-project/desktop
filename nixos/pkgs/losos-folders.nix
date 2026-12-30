# A person's folders as their Flatpak apps see them, behind a question
# (nixos/modules/flatpak-folders.nix, docs/flatpak-folders.md).
#
# Built from src/losos-folders. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-folders";
  version = "0.1.0";

  # Which folders an app's permissions come to. The file system itself needs
  # /dev/fuse: nixos/tests/flatpak-folders.nix.
  doCheck = true;

  meta = {
    description = "Ask before a Flatpak app opens one of the person's folders";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-folders";
  };
}
