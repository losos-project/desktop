# What the Cargo workspace takes from git, with its hashes, for the builds of
# workspace.nix.
{ lib }:
let
  # LosOS's edge path rule (src/losos-netd/src/edge.rs), from git.
  edgePathHash = "sha256-cDHVnD8JdAODLlzhR/4l3OEFtY6VawyEH52spAhrhS8=";

  # losos-project/common's crates (src/*/Cargo.toml), from the revision its
  # modules come from, whose hash flake.lock has. A crate left at another one
  # would bring a second copy of the shared code, so it stops the build.
  commonLock = (lib.importJSON ../../flake.lock).nodes.common.locked;
  commonRev = commonLock.rev;
  commonHash = commonLock.narHash;
  commonSource =
    let
      source = "git+https://github.com/losos-project/common?rev=${commonRev}#${commonRev}";
      isCommon = lib.hasInfix "github.com/losos-project/common";
      others = lib.filter (p: isCommon (p.source or "") && p.source != source) (
        (lib.importTOML ../../Cargo.lock).package
      );
    in
    assert lib.assertMsg (others == [ ])
      "Cargo.lock has losos-project/common at another revision than flake.lock's ${commonRev}: ${
        lib.concatMapStringsSep ", " (p: p.name) others
      }. Move every `rev` in src/*/Cargo.toml with it.";
    source;

  outputHashes = {
    "git+https://github.com/dasmatus/losos?rev=e9e0c30ff1123ba114eb43c0f6a4ec4ac33a658b#e9e0c30ff1123ba114eb43c0f6a4ec4ac33a658b" =
      edgePathHash;
    ${commonSource} = commonHash;
  };
in
{
  inherit edgePathHash commonHash outputHashes;
}
