# crun that runs a container as a libkrun machine, for losos-app-machine
# (docs/app-machines.md): `krun`, as crun is called for that. Podman keeps
# nixpkgs' own crun for every other container.
#
# The patch lets a machine have some of the host's sockets, which nixpkgs'
# crun has no way to say, has the machine end when its container is stopped,
# which it ignored, and has passt listen on nothing: an app's machine
# is not a server, and listening on every port, crun's way, takes more open
# files than a person may have.
{
  runCommand,
  crun,
  libkrun,
  passt,
}:

let
  patched =
    # With a network card, so that a machine is offline when its container is.
    (crun.override { libkrun = libkrun.override { withNet = true; }; }).overrideAttrs (old: {
      patches = (old.patches or [ ]) ++ [ ../patches/crun-app-machines.patch ];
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
