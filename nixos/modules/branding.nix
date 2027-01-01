# Whose OS this looks like: the name, the logo, the accent color and the
# wallpaper (docs/branding.md). The boot screens take them from here, and
# derisk reads them from /etc/os-release each time it starts, so a changed
# brand changes no package. Imported by the OS (base.nix) and the installer.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.losos.branding;
  icon = config.system.nixos.distroId;

  own = import ../branding/logo.nix {
    inherit pkgs;
    inherit (config.losos.common.branding) salmon;
  };

  # Another logo on the same square as the OS's own, at the same two sizes.
  given =
    pkgs.runCommand "losos-given-logo" { nativeBuildInputs = [ pkgs.buildPackages.imagemagick ]; }
      ''
        mkdir $out
        magick ${cfg.logo} -background none -resize 1024x1024 -gravity center \
          -extent 1024x1024 -strip PNG32:$out/logo.png
        magick $out/logo.png -resize 50% -strip PNG32:$out/monitor.png
      '';

  # The logo as an icon, where os-release's LOGO is looked up.
  icons =
    pkgs.runCommand "losos-logo-icons" { nativeBuildInputs = [ pkgs.buildPackages.imagemagick ]; }
      ''
        for size in 48 64 128 256 512; do
          dir=$out/share/icons/hicolor/''${size}x$size/apps
          mkdir -p $dir
          magick ${cfg.pictures}/logo.png -filter Lanczos -resize $size -strip PNG32:$dir/${icon}.png
        done
      '';
in
{
  options.losos.branding = {
    name = mkOption {
      type = types.str;
      default = "LosOS Desktop";
      description = ''
        What the OS calls itself: on the boot screens, in os-release, in
        derisk's search field and as the sender of its notifications.
      '';
    };

    logo = mkOption {
      type = types.nullOr types.path;
      default = null;
      example = lib.literalExpression "./logo.png";
      description = ''
        The logo, a PNG on a transparent ground, at best 1024 pixels square:
        on the boot screens, the login screen and the desktop's default
        wallpaper. null is LosOS Desktop's own, whose salmon swims while the
        computer starts; any other logo stands still.
      '';
    };

    accent = mkOption {
      type = types.nullOr (types.strMatching "#[0-9a-fA-F]{6}");
      default = null;
      example = "#e8590c";
      description = ''
        The accent color of everyone who picked none in Settings, and of the
        login screen and the line on the boot screen. null is derisk's own.
      '';
    };

    wallpaper = mkOption {
      type = types.nullOr types.path;
      default = null;
      example = lib.literalExpression "./wallpaper.jpg";
      description = ''
        The picture of the login screen and of everyone who picked no
        wallpaper in Settings. null is derisk's gradient with the logo on it.
      '';
    };

    pictures = mkOption {
      type = types.package;
      internal = true;
      readOnly = true;
      default = if cfg.logo == null then own else given;
      description = "The logo as logo.png, and monitor.png for the boot screen.";
    };

    icons = mkOption {
      type = types.package;
      internal = true;
      readOnly = true;
      description = "The logo as an icon named as os-release's LOGO says.";
    };
  };

  config = {
    losos.branding.icons = icons;
    system.nixos.distroName = lib.mkDefault cfg.name;
    system.nixos.extraOSReleaseArgs = {
      LOGO = icon;
    }
    // lib.optionalAttrs (cfg.accent != null) { DERISK_ACCENT = cfg.accent; }
    // lib.optionalAttrs (cfg.wallpaper != null) { DERISK_WALLPAPER = "${cfg.wallpaper}"; };
    environment.systemPackages = [ icons ];

    # What common draws every still boot picture from: Limine's menu, GRUB's
    # and the stub's splash.
    losos.common.branding.mark = "${cfg.pictures}/logo.png";
  };
}
