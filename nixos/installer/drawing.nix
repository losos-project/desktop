# What derisk draws the installer with, as on the installed system
# (../modules/desktop.nix).
{ pkgs, ... }:

{
  # Mesa, for derisk's GLES renderer and the GBM buffers it scans out.
  hardware.graphics.enable = true;

  # derisk asks for its fonts by name: Inter for the pages, and Hack for the
  # log and the recovery key, without the icons only a terminal prints. When
  # neither was here, fontconfig answered DejaVu Sans for both.
  fonts.packages = [
    pkgs.inter
    pkgs.hack-font
  ];
  fonts.fontconfig.defaultFonts = {
    sansSerif = [ "Inter" ];
    monospace = [ "Hack" ];
  };
}
