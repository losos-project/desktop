# waypipe for PureDarwin (darwin-rust.nix): the machine's half of an app's
# windows, which it sends to waypipe here over vsock (docs/macos-apps.md).
#
# waypipe is written for Linux and the BSDs. The patch gives it the calls that
# Darwin has instead of ppoll, memfd_create, pipe2 and pidfd_open, and lets it
# use vsock there. Shared memory only: the machine's card is not this PC's, so
# no buffer of it means anything here (docs/not-done.md).
{ callPackage, waypipe }:

callPackage ./darwin-rust.nix { } {
  pname = "darwin-waypipe";
  inherit (waypipe) version src;
  patches = [ ../patches/waypipe-darwin.patch ];

  bin = "waypipe";
  inherit (waypipe) cargoDeps;
  registry = "source-registry-0";
  # No compression, video or GPU buffers.
  cargoArgs = [ "--no-default-features" ];

  meta = waypipe.meta // {
    description = "waypipe for PureDarwin";
  };
}
