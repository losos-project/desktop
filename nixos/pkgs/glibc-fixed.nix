# glibc with the fixes that nixpkgs has in `staging` and not yet in its
# release channel, for an image to hold in place of nixpkgs' own
# (losos-project/desktop's docs/building.md, "glibc fixes before nixpkgs").
#
# A new glibc in nixpkgs rebuilds every package, so its fixes wait weeks.
# Here only glibc is built, and it takes the store paths of the one it
# replaces: every other package stays as cache.nixos.org has it.
{
  lib,
  fetchurl,
  runCommand,
  nix,
  # Every glibc the image has, a 32-bit one among them.
  glibcs,
}:

let
  # staging's patch level, and its patch from the release to there.
  # tools/update-glibc moves these three lines.
  level = "2.44-109";
  revision = "fd47f166582a9feb6a6c80d5fe90e39b7042cbca";
  hash = "sha256-5+DxI34Q9rBL6U7ZAiNvtD4FyD6T7PdN8zl61c4/nlA=";

  isBranch = patch: lib.hasSuffix "-master.patch" (baseNameOf patch);
  branch = fetchurl {
    url = "https://raw.githubusercontent.com/NixOS/nixpkgs/${revision}/pkgs/development/libraries/glibc/${lib.versions.majorMinor level}-master.patch";
    inherit hash;
  };
  fix =
    glibc:
    glibc.overrideAttrs (old: {
      patches = map (patch: if isBranch patch then branch else patch) old.patches;
    });

  # Once the channel has caught up, nothing is replaced: nixpkgs' glibc is
  # the newer one, and this file waits for the next flaw.
  older = lib.filter (glibc: lib.versionOlder (lib.getVersion glibc.name) level) glibcs;

  # The outputs of each that a running system can have.
  swaps = lib.concatMap (
    glibc:
    map
      (output: {
        old = glibc.${output};
        new = (fix glibc).${output};
      })
      [
        "out"
        "bin"
        "getent"
      ]
  ) older;

  # The fixed outputs, each naming itself and the others by the old paths. It
  # fails when one has other files than what it replaces, or needs a store path
  # that one did not, which the image might not have.
  inPlace = runCommand "glibc-${level}-in-place" { nativeBuildInputs = [ nix ]; } ''
    needs() { grep -rhoaE '${builtins.storeDir}/[0-9a-z]{32}-' "$1" | sort -u; }
    files() { (cd "$1" && find . | sort); }
    mkdir $out
    ${lib.concatMapStrings (swap: ''
      old=$(basename ${swap.old}) new=$(basename ${swap.new})
      echo "s|''${new:0:32}|''${old:0:32}|g" >> names
    '') swaps}
    ${lib.concatMapStrings (swap: ''
      target=$out/$(basename ${swap.old})
      nix-store --dump ${swap.new} | sed -f names | nix-store --restore $target
      diff <(files ${swap.old}) <(files $target)
      needs ${swap.old} > had
      needs $target > has
      test -z "$(comm -13 had has)"
    '') swaps}
  '';
in
{
  inherit inPlace level;

  # What a partition of `image.repart` needs on top of its storePaths.
  partition = lib.optionalAttrs (swaps != [ ]) {
    contents = lib.listToAttrs (
      map (swap: {
        name = builtins.unsafeDiscardStringContext "${swap.old}";
        value.source = "${inPlace}/${baseNameOf swap.old}";
      }) swaps
    );
    repartConfig.ExcludeFiles = map (swap: "${swap.old}") swaps;
  };
}
