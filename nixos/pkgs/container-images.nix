# The container images that Windows and macOS app support run in, by dockur:
# https://github.com/dockur/windows and https://github.com/dockur/macos.
#
# Each is named by its version and by the digest of its manifest, which is
# what Podman downloads by and checks every layer against. A version alone is
# a tag, which its owner can point at another image. To move one, take the
# digest the registry gives for the new version, and the size of its layers
# for the progress bar (image_bytes in src/losos-app-support/src/guest.rs).
{ lib }:

lib.mapAttrs
  (
    name: image:
    lib.throwIfNot (
      builtins.match ".*:[^:@]+@sha256:[0-9a-f]{64}" image != null
    ) "container-images.nix: ${name}'s image has to end in the digest of its manifest: ${image}" image
  )
  {
    windows = "ghcr.io/dockur/windows:6.05@sha256:0cff9eb0e7aee9953e55bc682852ca4fdca233145a58ae1ec94f0b0c01a2ed30";
    macos = "ghcr.io/dockur/macos:3.12@sha256:08d1bcaac74ad44d548b7ce683b3dded083512d2a0d26416f9a620b763f8ea3d";
  }
