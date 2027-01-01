# Flatpak with a stricter sandbox around each app (docs/flatpak-sandbox.md).
#
# 1.18.6 closes a way out of the sandbox through Flatpak's portal
# (CVE-2026-133845) and one to a root program through an app's extra data
# (CVE-2026-133842). Once nixpkgs has it, the version and the source go from
# here, and the assertion below says when.
{
  lib,
  callPackage,
  flatpak,
  fetchurl,
}:

assert lib.assertMsg (lib.versionOlder flatpak.version "1.18.6") ''
  nixpkgs has Flatpak ${flatpak.version}: take the version and the source out of
  nixos/pkgs/flatpak-hardened.nix, and leave the patch.
'';

(flatpak.override { bubblewrap = callPackage ./bubblewrap-hardened.nix { }; }).overrideAttrs (
  finalAttrs: old: {
    version = "1.18.6";
    src = fetchurl {
      url = "https://github.com/flatpak/flatpak/releases/download/${finalAttrs.version}/flatpak-${finalAttrs.version}.tar.xz";
      hash = "sha256-qCKvrPw6Nhltv3+lZ/jTZhFHeVZBRpA/zu8IBbUUehQ=";
    };
    patches = old.patches ++ [
      ../patches/flatpak-sandbox.patch
      # The permission `jit`, without which bubblewrap gets --no-jit (docs/jit.md)
      ../patches/flatpak-jit.patch
    ];
  }
)
