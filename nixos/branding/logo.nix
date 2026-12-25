# LosOS Desktop's logo: the 🖥️ emoji with LosOS's salmon in front of the
# monitor. The salmon is smaller than the monitor: its tail and its head reach
# onto the frame, so it reads as in front of the screen and not as a picture
# on it, and nothing of it leaves the monitor.
# The emoji is Noto's drawing (monitor.svg), the salmon losos-project/common's
# (CREDITS.md credits both).
#
#   logo.png      the logo, 1024 px square on a transparent ground: every
#                 still boot picture (losos.common.branding.mark), the
#                 README's and the documentation's (docs/images/logo.png, a
#                 copy: `nix build .#logo` draws it again)
#   monitor.png   the monitor and the shadow on it, the same square at half
#                 the size, for the boot screen's salmon to swim in front of
{ pkgs, salmon }:

pkgs.runCommand "losos-desktop-logo"
  {
    nativeBuildInputs = [
      pkgs.buildPackages.imagemagick
      pkgs.buildPackages.librsvg
    ];
  }
  ''
    mkdir $out
    rsvg-convert --width 1024 --height 1024 ${./monitor.svg} --output monitor.png

    # The salmon where it lies on the square (splash.script has the same
    # numbers), and its shadow.
    magick -size 1024x1024 xc:none \
      \( ${salmon} -trim +repage -filter Lanczos -resize 800x \) \
      -geometry +112+78 -composite PNG32:salmon.png
    magick salmon.png -channel A -evaluate multiply 0.6 +channel \
      -fill black -colorize 100 -background none -virtual-pixel transparent \
      -distort SRT '0,0 1 0 0,14' -blur 0x18 PNG32:shadow.png
    magick monitor.png shadow.png -compose Atop -composite PNG32:shaded.png
    magick shaded.png salmon.png -composite -strip PNG32:$out/logo.png
    magick shaded.png -resize 50% -strip PNG32:$out/monitor.png
  ''
