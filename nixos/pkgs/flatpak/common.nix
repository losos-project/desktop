# The shell every Flatpak staging in this directory shares: ELF rewriting
# (interpreter, RUNPATH, the hardened allocator), store-path rewriting in
# text files, and copying a payload's whole runtime closure flat.
{ pkgs }:

let
  interp = "/usr/lib/ld-linux-x86-64.so.2";
in
{
  inherit interp;
  common = ''
    fix_elf() {
      chmod u+w "$1" 2>/dev/null || true
      elf_interp=$(patchelf --print-interpreter "$1" 2>/dev/null || true)
      if [ -n "$elf_interp" ]; then
        patchelf --set-interpreter ${interp} --force-rpath \
          --set-rpath "$2" "$1" || return 0
        patchelf --add-needed libhardened_malloc.so "$1" 2>/dev/null || true
      else
        patchelf --force-rpath --set-rpath "$2" "$1" 2>/dev/null || true
      fi
    }
    fix_tree() {
      find "$1" -type f | while IFS= read -r f; do
        head -c 4 "$f" 2>/dev/null | grep -q "$(printf '\177ELF')" && fix_elf "$f" "$2" || true
      done
    }
    rewrite_paths() {
      prefix=$1; dir=$2; shift 2
      for p in "$@"; do
        # No match is the common case, and grep says so with exit 1.
        grep -rlI -- "$p" "$dir" 2>/dev/null | while IFS= read -r f; do
          sed -i "s|$p/bin|$prefix/bin|g; s|$p/lib|$prefix/lib|g; s|$p/share|$prefix/share|g; s|$p|$prefix|g" "$f" || true
        done || true
      done
    }
    # Every library in the runtime closure of the given store paths, flat
    # in one directory: the versioned sonames and their unversioned links
    # dereference to the same blobs, which OSTree stores once.
    copy_closure_libs() {
      dest=$1; shift
      mkdir -p "$dest"
      for p in $(nix-store -qR "$@"); do
        [ -d "$p/lib" ] && cp -aL "$p"/lib/. "$dest"/ 2>/dev/null || true
      done
    }
  '';
}
