# The `line-limit` flake check: no source file passes 200 lines, and the files
# that already did, listed in line-limit.json, may not grow.
{ pkgs, self }:
pkgs.runCommand "line-limit" { nativeBuildInputs = [ pkgs.bun ]; } ''
  export HOME=$TMPDIR
  bun ${./.}/check-lines.ts ${self}
  touch $out
''
