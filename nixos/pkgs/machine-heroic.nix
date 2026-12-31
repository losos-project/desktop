# Heroic for the games machine (guest/games.nix), whose environments have the
# machine's own languages alone (machine-fhs-env.nix): its own, and the one of
# umu, which starts its Windows games. Heroic itself is nixpkgs' build with
# umu's place in it changed, so nothing is compiled here.
{ pkgs, buildFHSEnv }:

let
  inherit (pkgs) heroic heroic-unwrapped umu-launcher;
  steam = pkgs.steam.override { inherit buildFHSEnv; };
  umu = umu-launcher.override { inherit steam; };
in
heroic.override {
  inherit steam;
  heroic-unwrapped =
    pkgs.runCommand heroic-unwrapped.name
      {
        inherit (heroic-unwrapped) version meta;
        disallowedReferences = [
          heroic-unwrapped
          umu-launcher
        ];
      }
      ''
        cp -r ${heroic-unwrapped} $out
        chmod -R u+w $out
        find $out -type f -exec sed -i "s|${umu-launcher}|${umu}|g; s|${heroic-unwrapped}|$out|g" {} +
      '';
}
