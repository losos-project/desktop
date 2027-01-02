# A Nix closure that runs from inside a Flatpak sandbox, where there is no
# /nix: `prefix` is /app for an app and /usr for the runtime.
#
# "/nix/store/", "/app/store/" and "/usr/store/" are eleven characters each,
# so every store path in every file, a program's string table included, is
# rewritten in place. Interpreters, RUNPATHs, wrapper scripts and compiled-in
# paths then all lead to the copy, and nothing of the runtime's own is
# replaced: each program keeps the libc and libraries it was built with. Only
# a store path that `inPlace` has too is taken from there (glibc-fixed.nix).
{ pkgs, inPlace }:

{
  relocate =
    {
      name,
      prefix,
      roots,
      postBuild ? "",
    }:
    assert builtins.stringLength prefix == 4;
    pkgs.runCommand name
      {
        closure = pkgs.closureInfo { rootPaths = roots; };
        nativeBuildInputs = [ pkgs.perl ];
        # The copies are finished programs.
        dontFixup = true;
      }
      ''
        store=$out/store
        mkdir -p $store
        while read -r path; do
          fixed=${inPlace}/$(basename "$path")
          [ -e "$fixed" ] || fixed=$path
          cp -a "$fixed" $store/
        done < $closure/store-paths
        chmod -R u+w $store

        find $store -type l -lname '/nix/store/*' -print0 |
          while IFS= read -r -d "" link; do
            target=$(readlink "$link")
            ln -sfn "${prefix}/store/''${target#/nix/store/}" "$link"
          done
        # One shell per batch: two greps writing to one pipe mix their names.
        find $store -type f -print0 |
          xargs -0 -P "$NIX_BUILD_CORES" -n 200 sh -c '
            grep -lZF /nix/store/ "$@" |
              xargs -0 -r perl -0777 -pi -e "s{/nix/store/}{${prefix}/store/}g"
          ' relocate

        if grep -rqF /nix/store/ $store; then
          echo "a /nix/store path is left in the copy" >&2
          exit 1
        fi
        ${postBuild}
      '';
}
