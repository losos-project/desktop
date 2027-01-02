# A part of the root Cargo workspace as a workspace of its own: the same
# Cargo.toml with fewer members, and the packages of Cargo.lock that those
# reach. One workspace holds every crate (Cargo.toml), but a build that took
# all of Cargo.lock would fetch Danube's GPUI for every program, and carry
# every program's crates on Danube's CD.
#
#   workspacePart (path: lib.hasPrefix "src/danube/" path)
#
# takes the members whose path the function accepts, and gives their paths
# (`members`) and sources (`files`, or `filesOf` some of them), the two
# generated files as eval-time store paths (`cargoToml`, `cargoLock`), and all
# three laid out to build (`src`).
#
# A package's dependencies in Cargo.lock include the optional ones that any
# member turns on, so a part keeps a few crates that only the other part
# compiles. Cargo drops them from its lock when it builds, never changing a
# version: build with --offline, not --locked. (macOS builds its app server
# online, macos-app-support.nix, and takes neither.)
{ lib, runCommand }:
wanted:
let
  root = ../..;
  manifest = builtins.readFile (root + "/Cargo.toml");
  members = lib.filter wanted (builtins.fromTOML manifest).workspace.members;

  # Everything but the list of members and one lint is kept as it is written.
  around = builtins.split "\nmembers = \\[[^]]*]\n" manifest;
  cargoToml =
    assert lib.assertMsg (lib.length around == 3) "Cargo.toml must have one `members = [` list";
    builtins.toFile "Cargo.toml" (
      lib.head around
      + "\nmembers = ${builtins.toJSON members}\n"
      # What only the other members use is no mistake here.
      + lib.replaceStrings
        [ ''unused_workspace_dependencies = "deny"'' ]
        [ ''unused_workspace_dependencies = "allow"'' ]
        (lib.last around)
    );

  # Cargo.lock's packages, each with its own text, so that what is kept is
  # Cargo's writing and not a second serialiser's.
  lockText = builtins.readFile (root + "/Cargo.lock");
  blocks = lib.splitString "[[package]]\n" lockText;
  packages = lib.zipListsWith (
    package: text: package // { inherit text; }
  ) (builtins.fromTOML lockText).package (lib.tail blocks);
  byName = lib.groupBy (p: p.name) packages;

  # A dependency is "name", "name version" or "name version (source)",
  # whichever names one package of the lock.
  find =
    dependency:
    let
      parts = lib.splitString " " dependency;
      part = lib.elemAt parts;
      count = lib.length parts;
    in
    lib.findSingle
      (p: (count < 2 || p.version == part 1) && (count < 3 || "(${p.source or ""})" == part 2))
      (throw "Cargo.lock has no package ${dependency}")
      (throw "Cargo.lock has more than one package ${dependency}")
      byName.${part 0};
  node = p: {
    key = "${p.name} ${p.version} ${p.source or ""}";
    package = p;
  };
  reached = lib.genericClosure {
    startSet = map (
      m: node (find (builtins.fromTOML (builtins.readFile (root + "/${m}/Cargo.toml"))).package.name)
    ) members;
    operator = n: map (d: node (find d)) (n.package.dependencies or [ ]);
  };
  kept = lib.genAttrs' reached (n: lib.nameValuePair n.key null);
  cargoLock = builtins.toFile "Cargo.lock" (
    lib.head blocks
    + lib.concatMapStrings (p: "[[package]]\n" + p.text) (
      lib.filter (p: kept ? ${(node p).key}) packages
    )
  );

  # A local `cargo build` leaves target/ beside the sources; it is gitignored,
  # but a path source would still copy all of it into the store.
  filesOf =
    chosen:
    lib.fileset.toSource {
      inherit root;
      fileset = lib.fileset.unions (
        # What src/losos-words builds in.
        lib.optional (lib.elem "src/losos-words" chosen) (root + "/locales")
        ++ map (
          m: lib.fileset.difference (root + "/${m}") (lib.fileset.maybeMissing (root + "/${m}/target"))
        ) chosen
      );
    };
  files = filesOf members;
in
{
  inherit
    members
    cargoToml
    cargoLock
    files
    filesOf
    ;
  # Named as crane names what it unpacks, since the path is in Cargo's
  # fingerprints of the shared dependencies.
  src = runCommand "source" { } ''
    cp -r --no-preserve=ownership ${files} $out
    chmod -R u+w $out
    cp ${cargoToml} $out/Cargo.toml
    cp ${cargoLock} $out/Cargo.lock
  '';
}
