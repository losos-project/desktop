# The box's programs for losos-box.nix, as the box's own tree (`src`) builds
# them, but with the desktop's nixpkgs. That is newer than the box's, and its
# cargo hook makes its crates link the system's AWS-LC and SQLite, found with
# pkg-config, instead of building their own.
{ hostPkgs, src }:

let
  packages = import "${src}/nix/packages.nix" { pkgs = hostPkgs; };
in
{
  inherit (packages) losos-plugins;
  losos-ctl = packages.losos-ctl.overrideAttrs (old: {
    nativeBuildInputs = old.nativeBuildInputs ++ [ hostPkgs.pkg-config ];
    buildInputs = (old.buildInputs or [ ]) ++ [
      hostPkgs.aws-lc
      hostPkgs.sqlite
    ];
  });
}
