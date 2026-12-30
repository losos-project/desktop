# The LosOS part of the runtime, merged over the mirrored Flathub
# Platform by tools/flatpak-runtime (export.nix says why each piece is
# staged the way it is): Flathub's runtime carries what Flathub's apps
# need, and this closure is what LosOS adds on top of the mirror — the
# hardened allocator every app is linked against, QEMU, libvirt and their
# helpers so an app granted /dev/kvm can run machines, and Inter, the
# interface font derisk and GPUI look up by name.
{ pkgs }:

let
  inherit (pkgs) lib;
  inherit (import ./common.nix { inherit pkgs; }) common;

  # The part of the runtime that is ours, merged over the mirrored
  # Flathub Platform by tools/flatpak-runtime: what Flathub's apps need is
  # Flathub's, and what LosOS adds is this closure — the hardened allocator,
  # QEMU and libvirt so an app may run machines, and the interface font
  # derisk looks up by name. Staged under $out/usr with the runtime's
  # RUNPATH (/usr/lib only: these programs are the runtime's own).
  mkRuntimeOverlay =
    {
      pkgsList,
    }:
    pkgs.stdenv.mkDerivation {
      pname = "losos-flatpak-runtime-overlay";
      version = "25.08";
      dontUnpack = true;
      # postFixup sets RUNPATHs; stdenv shrink-rpath would strip them.
      dontPatchELF = true;
      nativeBuildInputs = with pkgs; [
        nix
        patchelf
        coreutils
        gnused
        gawk
        gnugrep
      ];
      buildPhase = ''
        runHook preBuild
        ${common}
        mkdir -p usr/lib usr/bin usr/share
        # /usr/lib/ld-linux-x86-64.so.2, which every staging names as its
        # interpreter, arrives with the closure copy below (glibc's own);
        # merged over the mirror it replaces the mirror's lib64 loader, so
        # the runtime's libc and loader stay one release.
        copy_closure_libs usr/lib ${lib.concatMapStringsSep " " (d: "${d}") pkgsList}
        for d in ${lib.concatMapStringsSep " " (d: "${d}") pkgsList}; do
          [ -d "$d/bin" ] && cp -aL "$d"/bin/. usr/bin/ || true
          [ -d "$d/share" ] && cp -aL "$d"/share/. usr/share/ || true
        done
        rewrite_paths /usr usr ${lib.concatMapStringsSep " " (d: "${d}") pkgsList}
        mkdir -p $TMPDIR/out
        cp -a usr $TMPDIR/out/usr
        runHook postBuild
      '';
      installPhase = ''
        mkdir -p $out
        cp -a $TMPDIR/out/usr $out/usr
      '';
      # After stdenv's fixup hooks, whose shrink-rpath would strip our
      # RUNPATH (/usr/lib is no store dependency) and whose strip phase
      # is welcome to run first.
      postFixup = ''
        ${common}
        fix_tree $out/usr/bin /usr/lib
        fix_tree $out/usr/lib /usr/lib
      '';
    };

in
mkRuntimeOverlay {
  pkgsList = with pkgs; [
    graphene-hardened-malloc
    qemu_kvm
    libvirt
    swtpm
    dnsmasq
    inter
    bash
    coreutils
  ];
}
