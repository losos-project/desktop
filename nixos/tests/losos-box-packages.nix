# The box's programs for losos-box.nix, as the box's own tree (`src`) builds
# them, but with the desktop's nixpkgs. That is newer than the box's, and its
# cargo hook makes aws-lc-sys link the system's AWS-LC, which it finds with
# pkg-config, and stop if there is none.
{ hostPkgs, src }:

let
  packages = import "${src}/nix/packages.nix" { pkgs = hostPkgs; };
in
{
  inherit (packages) losos-plugins;
  losos-ctl = packages.losos-ctl.overrideAttrs (old: {
    nativeBuildInputs = old.nativeBuildInputs ++ [ hostPkgs.pkg-config ];
    buildInputs = (old.buildInputs or [ ]) ++ [ hostPkgs.aws-lc ];
  });
}
