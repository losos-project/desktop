# crun that runs a container as a libkrun machine, for losos-app-machine
# (docs/app-machines.md): `krun`, as crun is called for that. Podman keeps
# nixpkgs' own crun for every other container.
#
# The patch lets a machine have some of the host's sockets, which nixpkgs'
# crun has no way to say, has the machine end when its container is stopped,
# which it ignored, and has passt listen on nothing: an app's machine
# is not a server, and listening on every port, crun's way, takes more open
# files than a person may have. DHCP names 10.0.2.3; passt forwards those
# queries to pasta, which reaches resolved. The guest cannot open 127.0.0.1.
#
# libkrun's own patch has a machine keep what it read from the folders it
# may only read, the Nix store and the apps, whose files do not change under
# it. libkrun has it forget a file whenever a program opens it, so an app's
# libraries crossed into the machine again for every program that loads them.
# Another patch has the host give a machine its memory 2 MiB at a time, not
# 4 KiB. A kernel that starts fills 16 MiB for each GiB of memory it has.
# The last one has a machine wait until its kernel knows its input and output
# by name. One that starts fast was sooner, and what its app said was lost.
# The wait reads how many ports there are from the command line: the kernel
# keeps only a few of those as the environment, and this one was last.
#
# A machine may be given the graphics card (docs/app-machines.md), whose
# commands virglrenderer takes from it: Venus alone, which passes Vulkan on.
# What else it can do has had holes too and is not built, or, with
# VIRGLRENDERER_NO_VIRGL, not started. Its patch takes out copies between
# images and the host's memory, whose size it does not check
# (CVE-2026-130505), and Mesa does without. It has a program of its own talk
# to the card, which crun would start by paths NixOS lacks, so virglrenderer
# starts it. libkrun would also pass a machine with a card on to sockets of
# the desktop's in the container. There are none, and its patch has it not try.
{
  runCommand,
  crun,
  libkrun,
  passt,
  virglrenderer,
}:

let
  virglrenderer' =
    (virglrenderer.override {
      nativeContextSupport = false;
      vaapiSupport = false;
    }).overrideAttrs
      (old: {
        patches = (old.patches or [ ]) ++ [ ../patches/virglrenderer-app-machines.patch ];
      });
  # With a network card, so that a machine is offline when its container is.
  libkrun' =
    (libkrun.override {
      withGpu = true;
      withNet = true;
      virglrenderer = virglrenderer';
    }).overrideAttrs
      (old: {
        patches = (old.patches or [ ]) ++ [
          ../patches/libkrun-app-machines.patch
          ../patches/libkrun-no-channels.patch
          ../patches/libkrun-huge-pages.patch
          ../patches/libkrun-early-output.patch
          ../patches/libkrun-dbg.patch
        ];
      });
  patched = (crun.override { libkrun = libkrun'; }).overrideAttrs (old: {
    patches = (old.patches or [ ]) ++ [
      ../patches/crun-app-machines.patch
      ../patches/crun-render-server.patch
    ];
    postPatch = (old.postPatch or "") + ''
      substituteInPlace src/libcrun/handlers/krun.c \
        --replace-fail '"/usr/bin/passt"' '"${passt}/bin/passt"'
    '';
  });
in
runCommand "krun-app-machines" { meta.mainProgram = "krun"; } ''
  mkdir -p $out/bin
  ln -s ${patched}/bin/crun $out/bin/krun
''
