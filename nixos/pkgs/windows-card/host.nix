# losos-windows-card, which draws Windows' commands with the PC's card
# (docs/windows-graphics.md, nixos/modules/windows-card.nix).
{
  lib,
  losos-workspace,
  virglrenderer,
}:

losos-workspace.member {
  pname = "losos-windows-card";
  version = "0.1.0";

  buildInputs = [ (import ../virglrenderer-venus.nix { inherit virglrenderer; }) ];

  meta = {
    description = "Draws what Windows' apps draw with the PC's graphics card";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-windows-card";
  };
}
