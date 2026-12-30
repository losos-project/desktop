# What app-trial opens apps with: stock Flatpak, LosOS's, and a small desktop
# (docs/app-trial.md). `pkgs` is the flake's legacyPackages.
#
#   nix build --impure --expr \
#     'import ./tools/app-trial/kit.nix (builtins.getFlake (toString ./.)).legacyPackages.x86_64-linux'
pkgs:
let
  inherit (pkgs) lib;
  modules = ../../nixos/modules;

  stock = (import pkgs.path { inherit (pkgs.stdenv.hostPlatform) system; }).flatpak;
  launcher = pkgs.losos-app-machine;
  sandbox = import (modules + "/flatpak-sandbox.nix") { inherit pkgs lib; };
  runtime = import ../../nixos/pkgs/flatpak/runtime.nix { inherit pkgs; };

  # The launcher over stock Flatpak, to leave out what the patch does.
  stockTools = pkgs.runCommand "app-trial-stock-tools" { } ''
    cp -rs --no-preserve=mode ${launcher.tools} $out
    ln -sf ${stock}/bin/flatpak $out/bin/flatpak
  '';
  launcherOverStock = pkgs.runCommand "app-trial-launcher-over-stock" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
    program=${launcher}/bin/.losos-app-machine-wrapped
    [ -x "$program" ]
    makeWrapper $program $out/bin/flatpak --set LOSOS_APP_MACHINE_TOOLS ${stockTools}/bin --add-flags flatpak
    makeWrapper $program $out/libexec/flatpak-for-portal --set LOSOS_APP_MACHINE_TOOLS ${stockTools}/bin --add-flags portal
  '';

  desktop = pkgs.buildEnv {
    name = "app-trial-desktop";
    # util-linux for setpriv: an account can't reach what root has installed.
    paths = with pkgs; [
      dbus
      gnome-keyring
      grim
      sway-unwrapped
      xdg-desktop-portal
      xdg-desktop-portal-gtk
      xwayland
      util-linux
    ];
    pathsToLink = [
      "/bin"
      "/share"
    ];
  };
in
pkgs.linkFarm "app-trial-kit" {
  inherit stock;
  patched = pkgs.flatpak;
  launcher = launcher.flatpak;
  launcher-stock = launcherOverStock;
  bin = "${desktop}/bin";
  share = "${desktop}/share";
  "dbus-1/session.conf" = "${pkgs.dbus}/share/dbus-1/session.conf";
  "config/overrides/global" = sandbox.environment.etc."flatpak/overrides/global".source;
  "config/overrides/flathub" =
    "${import ../../nixos/pkgs/flatpak/exceptions.nix { inherit pkgs; }}/flathub";
  "no-config/.keep" = pkgs.emptyFile;
  overlay = runtime.overlay;
  preload = pkgs.writeText "preload" runtime.preload;
  "runtimes.json" = ../../nixos/pkgs/flatpak/runtimes.json;
  "flathub.flatpakrepo" = modules + "/flathub.flatpakrepo";
}
