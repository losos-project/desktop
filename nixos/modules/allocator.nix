# GrapheneOS's hardened_malloc as the allocator of every process, through
# losos-project/common's hardening module (flake.nix imports it beside these
# modules).
#
# nixpkgs' glibc reads /etc/ld-nix.so.preload where upstream glibc reads
# /etc/ld.so.preload, and loads what it names into every dynamically linked
# process ahead of libc, so malloc and free in all of them, C, C++ and Rust,
# are hardened_malloc's: slab canaries, zero-on-free, guard slabs, randomized
# slot reuse and quarantines, with metadata kept away from the heap it
# describes. Statically linked programs keep their own allocator, and so do
# Android's bionic-linked HALs on the GSI, which nothing here loads into.
#
# On a PC, derisk is built with mcsapi-hardened-malloc as its Rust global
# allocator, which links the same libhardened_malloc.so and frees through
# free_sized, so a free with a corrupted length aborts too.
#
# The Halium GSI (losos.allocator.deviceKernel) boots the phone's own kernel,
# so this cannot know its address space or page size when it is built.
# hardened_malloc's default reservation needs a 48-bit address space, where
# most Android kernels have 39 bits, and it is built for 4 KiB pages, where a
# few newer phones run 16 KiB ones. So on the GSI it is built for 39 bits and
# the initrd tries it first, in a process of its own; only when that process
# runs is it preloaded into the system. derisk does not link it there: a
# linked copy would take the desktop down on a phone where the trial failed.
{ config, lib, ... }:

let
  cfg = config.losos.allocator;
in
{
  options.losos.allocator.deviceKernel = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = ''
      The device's own kernel boots, as on the Halium GSI, rather than one
      this OS built: hardened_malloc is built for a 39-bit address space, and
      the initrd tries it before it is preloaded.
    '';
  };

  config = lib.mkMerge [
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
        inherit (cfg) deviceKernel;
      };
    }

    (lib.mkIf (!cfg.deviceKernel) {
      # After base.nix's overlay, which defines derisk.
      nixpkgs.overlays = lib.mkAfter [
        (final: prev: {
          derisk = prev.derisk.override { withHardenedMalloc = true; };
        })
      ];
    })
  ];
}
