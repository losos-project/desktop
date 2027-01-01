# What derisk draws the installer with, as on the installed system.
{
  # The same fonts: a network or a disk can be named in any script.
  imports = [ ../modules/fonts.nix ];

  # Mesa, for derisk's GLES renderer and the GBM buffers it scans out.
  hardware.graphics.enable = true;
}
