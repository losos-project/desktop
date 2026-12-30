# GrapheneOS's hardened_malloc as one file that can be preloaded into any
# program of a sandbox: Flathub's, on the runtime's libc, and Nix's, on
# their own (relocate.nix).
#
# Without its own C++ operators. Firefox and Chromium carry an allocator in
# their program, which wins over a preloaded one but defines fewer of those
# operators: the rest came from here, and Firefox stopped at its first
# aligned `new`. libstdc++'s operators call whichever malloc the program
# uses. This also leaves libc the only library it needs.
#
# hardened-malloc.c replaces its `free_sized` and adds what else an app needs.
{ graphene-hardened-malloc }:

graphene-hardened-malloc.overrideAttrs (old: {
  pname = "losos-flatpak-hardened-malloc";
  makeFlags = (old.makeFlags or [ ]) ++ [ "CONFIG_CXX_ALLOCATOR=false" ];
  postPatch = (old.postPatch or "") + ''
    cat ${./hardened-malloc.c} >> h_malloc.c
    substituteInPlace h_malloc.c --replace-fail 'EXPORT void h_free_sized' 'void h_free_sized'
    substituteInPlace include/h_malloc.h --replace-fail '#define h_free_sized free_sized' ""
  '';
})
