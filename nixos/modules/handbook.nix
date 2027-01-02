# The handbook in the search and the app grid: this documentation in Danube,
# from the image, so its pages are of the same version as the OS and open
# without a network. Every Flatpak may read them (docs.nix).
# The manual of NixOS is not here (base.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  name = config.system.nixos.distroName;

  entry = pkgs.makeDesktopItem {
    name = "losos-handbook";
    desktopName = "${name} handbook";
    comment = "Guides and help, also without internet";
    keywords = [
      "manual"
      "documentation"
      "docs"
      "wiki"
      "guide"
      "help"
    ];
    # Its first page, past the one for people who do not have the OS yet.
    exec = "danube file://${pkgs.losos-docs}/share/doc/losos/sections/index.html";
    # The logo of the OS, which the boot screens have too (splash.nix).
    icon = config.losos.common.branding.mark;
    categories = [
      "System"
      "Documentation"
    ];
  };
in
{
  config = lib.mkIf (config.losos.flatpak.url != null) {
    environment.systemPackages = [ entry ];
  };
}
