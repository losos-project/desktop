# Flatpak with a stricter sandbox around each app (docs/flatpak-sandbox.md).
{ callPackage, flatpak }:

(flatpak.override { bubblewrap = callPackage ./bubblewrap-hardened.nix { }; }).overrideAttrs (old: {
  patches = old.patches ++ [ ../patches/flatpak-sandbox.patch ];
})
