# GRUB's theme, for LosOS's layout (nixos/modules/grub.nix): the salmon,
# the name and the version above the menu, on the palette Limine's menu
# uses. The pictures come from losos-project/common's branding (`art` and
# `palette` are losos.common.branding's); common draws no GRUB theme, so
# the theme file and its fonts are this OS's own.
#
#   background.png   the card GRUB stretches to its screen mode
#   select_*.png     the selected entry's highlight, GRUB's nine-piece box
#   *.pf2            DejaVu Sans, in the sizes theme.txt names
{
  pkgs,
  art,
  palette,
  name,
  version,
}:

let
  inherit (palette)
    ground
    ink
    muted
    accent
    ;

  # The menu in the lower half of the screen, under the salmon.
  theme = pkgs.writeText "theme.txt" ''
    title-text: ""
    desktop-image: "background.png"
    desktop-color: "${ground}"

    + boot_menu {
      left = 22%
      width = 56%
      top = 50%
      height = 32%
      item_font = "DejaVu Sans Regular 16"
      selected_item_font = "DejaVu Sans Bold 16"
      item_color = "${ink}"
      selected_item_color = "${ground}"
      selected_item_pixmap_style = "select_*.png"
      item_height = 32
      item_padding = 12
      item_spacing = 6
      icon_width = 0
      icon_height = 0
      item_icon_space = 0
      scrollbar = false
    }

    + label {
      left = 0
      width = 100%
      top = 88%
      align = "center"
      id = "__timeout__"
      text = "Starting in %d s"
      color = "${muted}"
      font = "DejaVu Sans Regular 14"
    }
  '';

  background = art.card {
    name = "losos-desktop-grub-background.png";
    size = "1024x768";
    inherit ground;
    box = "280x190";
    top = 70;
    lines = [
      {
        text = name;
        y = 272;
        size = 48;
        colour = ink;
        bold = true;
      }
      {
        text = version;
        y = 340;
        size = 18;
        colour = muted;
      }
    ];
  };
in
pkgs.runCommand "losos-desktop-grub-theme"
  {
    nativeBuildInputs = [
      pkgs.buildPackages.imagemagick
      pkgs.buildPackages.grub2
    ];
  }
  ''
    mkdir $out
    cp ${background} $out/background.png
    for piece in c n s e w ne nw se sw; do
      magick -size 4x4 xc:'${accent}' PNG24:$out/select_$piece.png
    done
    grub-mkfont -s 16 -r 0x20-0x17F -o $out/dejavu-regular-16.pf2 ${art.typeface.regular}
    grub-mkfont -s 14 -r 0x20-0x17F -o $out/dejavu-regular-14.pf2 ${art.typeface.regular}
    grub-mkfont -s 16 -r 0x20-0x17F -o $out/dejavu-bold-16.pf2 ${art.typeface.bold}
    cp ${theme} $out/theme.txt
  ''
