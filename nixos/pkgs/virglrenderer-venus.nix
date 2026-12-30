# virglrenderer with Venus alone, which passes Vulkan on: for Flatpak apps'
# machines (crun-app-machines.nix) and for Windows (windows-card/host.nix).
# What else it can do has had holes too and is not built, or, with
# VIRGLRENDERER_NO_VIRGL, not started. The patch takes out copies between
# images and the host's memory, whose size it does not check
# (CVE-2026-130505), and Mesa does without. It has a program of its own talk
# to the card, which crun would start by paths NixOS lacks, so virglrenderer
# starts it.
{ virglrenderer }:

(virglrenderer.override {
  nativeContextSupport = false;
  vaapiSupport = false;
}).overrideAttrs
  (old: {
    patches = (old.patches or [ ]) ++ [ ../patches/virglrenderer-app-machines.patch ];
  })
