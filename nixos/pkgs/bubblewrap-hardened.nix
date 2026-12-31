# Bubblewrap with three more ways to shut a sandbox, which only Flatpak asks for
# (docs/flatpak-sandbox.md). Each is an option of its own, and without them
# bubblewrap does what it always did.
{ bubblewrap }:

bubblewrap.overrideAttrs (old: {
  patches = (old.patches or [ ]) ++ [
    # --close-dirs: no open folder from outside for the app
    ../patches/bubblewrap-close-dirs.patch
    # --landlock: the app opens only files in its sandbox
    ../patches/bubblewrap-landlock.patch
    # --mask-proc: nothing in /proc that describes the computer
    ../patches/bubblewrap-mask-proc.patch
  ];
})
