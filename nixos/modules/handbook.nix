# The handbook in the search and the app grid: this documentation in Danube.
# Danube has a machine of its own, without files of this computer, so its disc
# carries the pages (pkgs/danube-handbook.nix): they are of the same version as
# the OS and open without a network. The manual of NixOS is not here (base.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  name = config.system.nixos.distroName;

  open = pkgs.writeShellApplication {
    name = "losos-handbook";
    runtimeInputs = [
      config.systemd.package
      pkgs.coreutils
      pkgs.jq
      pkgs.libnotify
    ];
    text =
      builtins.replaceStrings
        [
          "@machine@"
          "@name@"
          "@icon@"
          "@inside@"
        ]
        [
          "danube"
          (lib.escapeShellArg name)
          (lib.escapeShellArg config.losos.common.branding.mark)
          "${../guest/losos-handbook.sh}"
        ]
        (builtins.readFile ./handbook.sh);
  };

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
    exec = lib.getExe open;
    # The logo of the OS, which the boot screens have too (splash.nix).
    icon = config.losos.common.branding.mark;
    categories = [
      "System"
      "Documentation"
    ];
  };
in
{
  environment.systemPackages = [ entry ];
}
