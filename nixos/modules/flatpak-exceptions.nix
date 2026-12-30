# What single apps are let do beyond flatpak-sandbox.nix
# (nixos/flatpak-exceptions). The patched Flatpak reads these after the
# overrides for all apps, for apps from the remote the folder is named after.
{ pkgs, ... }:

{
  environment.etc."flatpak/overrides/flathub".source =
    "${import ../pkgs/flatpak/exceptions.nix { inherit pkgs; }}/flathub";
}
