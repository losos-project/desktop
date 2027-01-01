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
  # The module alone, without the rest of NixOS whose options it sets.
  sandbox = lib.evalModules {
    specialArgs = { inherit pkgs; };
    modules = [
      (modules + "/flatpak-sandbox.nix")
      { _module.freeformType = with lib.types; lazyAttrsOf raw; }
    ];
  };
  runtime = import ../../nixos/pkgs/flatpak/runtime.nix { inherit pkgs; };

  # The launcher over stock Flatpak, to leave out what the patch does. Stock
  # Flatpak doesn't know the feature that the patch adds.
  stockProgram = pkgs.writeShellScript "flatpak" ''
    for argument; do
      shift
      case $argument in --allow=jit | --disallow=jit) ;; *) set -- "$@" "$argument" ;; esac
    done
    exec ${stock}/bin/flatpak "$@"
  '';
  stockTools = pkgs.runCommand "app-trial-stock-tools" { } ''
    cp -rs --no-preserve=mode ${launcher.tools} $out
    ln -sf ${stockProgram} $out/bin/flatpak
  '';
  launcherOverStock = pkgs.runCommand "app-trial-launcher-over-stock" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
    program=${launcher}/bin/.losos-app-machine-wrapped
    [ -x "$program" ]
    makeWrapper $program $out/bin/flatpak --set LOSOS_APP_MACHINE_TOOLS ${stockTools}/bin --add-flags flatpak
    makeWrapper $program $out/libexec/flatpak-for-portal --set LOSOS_APP_MACHINE_TOOLS ${stockTools}/bin --add-flags portal
  '';

  desktop = import ./desktop.nix pkgs;
in
pkgs.linkFarm "app-trial-kit" {
  inherit stock;
  inherit (desktop) bin share "dbus-1/session.conf";
  patched = pkgs.flatpak;
  launcher = launcher.flatpak;
  launcher-stock = launcherOverStock;
  "config/overrides/global" = sandbox.config.environment.etc."flatpak/overrides/global".source;
  "config/overrides/flathub" =
    "${import ../../nixos/pkgs/flatpak/exceptions.nix { inherit pkgs; }}/flathub";
  "no-config/.keep" = pkgs.emptyFile;
  overlay = runtime.overlay;
  preload = pkgs.writeText "preload" runtime.preload;
  "runtimes.json" = ../../nixos/pkgs/flatpak/runtimes.json;
  "flathub.flatpakrepo" = modules + "/flathub.flatpakrepo";
}
