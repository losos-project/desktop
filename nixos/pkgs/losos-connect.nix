# LosOS Connect (docs/moving.md), from its own repository, which has the
# package too: a Tauri app, so WebKitGTK draws it.
{ pkgs, source }:

import "${source}/nix/app.nix" {
  inherit pkgs;
  src = source;
  page = import "${source}/nix/page.nix" {
    inherit pkgs;
    src = source;
  };
}
