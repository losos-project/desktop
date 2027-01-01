# Starts derisk from its Flatpak, or the image's copy where that is missing,
# older or broken (nixos/modules/derisk-from-flatpak.nix,
# docs/derisk-from-flatpak.md).
#
# Built from src/losos-derisk. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-derisk";
  version = "0.1.0";

  # Which copy is used, in folders of the tests' own: no Flatpak or root
  # needed.
  doCheck = true;

  meta = {
    description = "Start derisk from its Flatpak or the image's copy";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-derisk";
  };
}
