# The source that one program of the workspace is built from: the crates it is
# made of, and for every other member only the manifest and empty targets,
# which Cargo needs to read the workspace. Without this, a change to any crate
# under src/ gave every program a new source, and rebuilt all of them.
#
#   workspaceSource { inherit lib runCommand part dummies; } [ "losos-netd" ]
#
# takes the packages that Cargo is asked for and adds the members they reach
# through `path` dependencies, for their builds and their tests. `dummies` is
# crane's source for the dependencies, which has the manifests and the targets.
#
# A crate that reads a file of another member has to name that member as a
# dependency; in the sandbox the file is not there otherwise.
{
  lib,
  runCommand,
  part,
  dummies,
}:
let
  root = ../..;
  manifests = lib.genAttrs part.members (m: lib.importTOML (root + "/${m}/Cargo.toml"));
  # Each package's folder, by its name.
  folders = lib.mapAttrs' (m: toml: lib.nameValuePair toml.package.name m) manifests;
  folderOf =
    package: folders.${package} or (throw "workspace-source.nix: no member is named ${package}");

  # The members a manifest names with `path`, whichever table they are in.
  pathsIn =
    toml:
    lib.concatMap
      (
        table:
        lib.mapAttrsToList (name: d: d.package or name) (
          lib.filterAttrs (_: d: lib.isAttrs d && d ? path) (toml.${table} or { })
        )
      )
      [
        "dependencies"
        "dev-dependencies"
        "build-dependencies"
      ];
  uses = toml: pathsIn toml ++ lib.concatMap pathsIn (lib.attrValues (toml.target or { }));

  node = package: { key = folderOf package; };
in
packages:
let
  real = map (n: n.key) (
    lib.genericClosure {
      startSet = map node packages;
      operator = n: map node (uses manifests.${n.key});
    }
  );
  files = part.filesOf real;
in
# Named as crane names what it unpacks, since the path is in Cargo's
# fingerprints of the shared dependencies.
runCommand "source" { } ''
  cp -r --no-preserve=ownership ${dummies} $out
  chmod -R u+w $out
  cp ${part.cargoToml} $out/Cargo.toml
  cp ${part.cargoLock} $out/Cargo.lock
  for member in ${lib.escapeShellArgs real}; do
    rm -r "$out/$member"
    cp -r --no-preserve=ownership "${files}/$member" "$out/$member"
  done
  # What src/losos-words builds in (workspace-part.nix).
  if [ -d ${files}/locales ]; then
    cp -r --no-preserve=ownership ${files}/locales $out/locales
  fi
''
