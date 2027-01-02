# Asks the security keys for Danube, from outside its Flatpak
# (nixos/modules/danube-flatpak.nix, docs/danube.md). The browser itself is
# built in CI against Arch's WebKit (src/danube/flatpak).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "danube-keys";
  version = "0.1.0";

  # No key is asked: a request that no key may hear of, over the socket.
  doCheck = true;

  meta = {
    description = "Asks the security keys for Danube, whose sandbox has none";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "danube-keys";
  };
}
