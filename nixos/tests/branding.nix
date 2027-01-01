# Another brand (docs/branding.md) reaches os-release, the icon theme and the
# boot screen, and LosOS Desktop's own is there without one.
{ pkgs, common }:

let
  inherit (pkgs) lib;
  system =
    brand:
    (pkgs.nixos {
      imports = [
        common.nixosModules.branding
        ../modules/branding.nix
        ../modules/splash.nix
      ];
      system = {
        nixos.distroId = "losos-desktop";
        stateVersion = "26.05";
      };
      losos.branding = brand;
    }).config;

  picture = pkgs.runCommand "logo.png" { nativeBuildInputs = [ pkgs.imagemagick ]; } ''
    magick -size 300x150 xc:'#ff0000' PNG32:$out
  '';
  own = system { };
  other = system {
    name = "Example OS";
    logo = picture;
    accent = "#e8590c";
    wallpaper = picture;
  };
  release = config: config.environment.etc.os-release.source;
  theme = config: "${config.losos.common.branding.splash.theme}/share/plymouth/themes/losos";
  icons = config: "${config.losos.branding.icons}/share/icons/hicolor";
in
pkgs.runCommand "branding" { nativeBuildInputs = [ pkgs.imagemagick ]; } ''
  has() { grep -qxF "$2" "$1" || { echo "$1 has no line $2"; cat "$1"; exit 1; }; }

  has ${release own} 'NAME="LosOS Desktop"'
  has ${release own} 'LOGO="losos-desktop"'
  ! grep DERISK_ ${release own}

  has ${release other} 'NAME="Example OS"'
  has ${release other} 'LOGO="losos-desktop"'
  has ${release other} 'DERISK_ACCENT="#e8590c"'
  has ${release other} 'DERISK_WALLPAPER="${picture}"'

  # The logo in the middle of a square that is clear around it.
  for icon in ${icons other}/*/apps/losos-desktop.png; do
    magick $icon -format '%[fx:w==h] %[fx:p{w/2,h/2}.a] %[fx:p{1,1}.a]' info: | grep -qx '1 1 0'
  done
  [ -e ${icons own}/512x512/apps/losos-desktop.png ]
  ! cmp ${icons own}/512x512/apps/losos-desktop.png ${icons other}/512x512/apps/losos-desktop.png

  # Only LosOS Desktop's own logo has the salmon in front of it.
  grep -q 'swims = 1;' ${theme own}/*.script
  grep -q 'swims = 0;' ${theme other}/*.script
  grep -q 'name = "Example OS";' ${theme other}/*.script
  touch $out
''
