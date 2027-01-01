# Bubblewrap with Petronell-Carnuntum: four patches that shut a sandbox further,
# which only Flatpak asks for (docs/flatpak-sandbox.md). Each is an option of its
# own, and without them bubblewrap does what it always did.
{ bubblewrap }:

bubblewrap.overrideAttrs (old: {
  patches = (old.patches or [ ]) ++ [
    # --close-dirs: no open folder from outside for the app
    ../patches/petronell-carnuntum/close-dirs.patch
    # --landlock: the app opens only files in its sandbox
    ../patches/petronell-carnuntum/landlock.patch
    # --mask-proc: nothing in /proc that describes the computer
    ../patches/petronell-carnuntum/mask-proc.patch
    # --no-jit: the app runs no machine code that it writes itself
    ../patches/petronell-carnuntum/no-jit.patch
  ];
})
