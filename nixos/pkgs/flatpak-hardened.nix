# Flatpak with a stricter sandbox around each app (docs/flatpak-sandbox.md).
{ callPackage, flatpak }:

(flatpak.override { bubblewrap = callPackage ./bubblewrap-hardened.nix { }; }).overrideAttrs (old: {
  patches = old.patches ++ [
    ../patches/flatpak-sandbox.patch
    # The permission `jit`, without which bubblewrap gets --no-jit (docs/jit.md)
    ../patches/flatpak-jit.patch
  ];
})
