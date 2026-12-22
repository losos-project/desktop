# GrapheneOS's hardened_malloc as the allocator of every process, through
# losos-project/common's hardening module (flake.nix imports it beside these
# modules).
#
# nixpkgs' glibc reads /etc/ld-nix.so.preload where upstream glibc reads
# /etc/ld.so.preload, and loads what it names into every dynamically linked
# process ahead of libc, so malloc and free in all of them, C, C++ and Rust,
# are hardened_malloc's: slab canaries, zero-on-free, guard slabs, randomized
# slot reuse and quarantines, with metadata kept away from the heap it
# describes. Statically linked programs keep their own allocator.
#
# derisk is built with mcsapi-hardened-malloc as its Rust global
# allocator, which links the same libhardened_malloc.so and frees through
# free_sized, so a free with a corrupted length aborts too.
{ lib, ... }:

{
  losos.common.hardening.malloc = {
    enable = true;
    # Not environment.memoryAllocator, which preloads a copy of the
    # library in a store path of its own. The library has no DT_SONAME,
    # so ld.so tells loaded objects apart by file, and derisk, linking
    # the package's copy, would map and initialize a second
    # hardened_malloc beside the preloaded one. Naming the package's own
    # file makes the two one mapping.
    preloadFrom = "package";
  };

  # After base.nix's overlay, which defines derisk.
  nixpkgs.overlays = lib.mkAfter [
    (final: prev: {
      derisk = prev.derisk.override { withHardenedMalloc = true; };
    })
  ];
}
