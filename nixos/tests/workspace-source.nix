# A program of the workspace is built from its own crate and the ones it uses
# (nixos/pkgs/workspace-source.nix), so that a change to one program does not
# rebuild the others, and none of its code or tests is left out.
{ pkgs, losos-workspace }:

let
  # Any that shows text has the translations of it.
  speaking = losos-workspace.sourceOf [ "losos-router" ];
  # losos-admin-call's one crate of its own is losos-vm-call.
  source = losos-workspace.sourceOf [ "losos-admin-call" ];
in
pkgs.runCommand "workspace-source" { } ''
  for crate in losos-admin-call losos-vm-call; do
    diff -r ${../../src}/$crate ${source}/src/$crate
  done

  # A crate it does not use has its manifest and two empty targets.
  test -f ${source}/src/losos-netd/Cargo.toml
  found=$(cd ${source}/src/losos-netd && find . -name '*.rs' | sort | tr '\n' ' ')
  if [ "$found" != "./src/lib.rs ./src/main.rs " ] ||
    cmp -s ${../../src}/losos-netd/src/main.rs ${source}/src/losos-netd/src/main.rs; then
    echo "losos-admin-call's source has losos-netd's code in it: $found" >&2
    exit 1
  fi

  diff -r ${../../locales} ${speaking}/locales
  touch $out
''
