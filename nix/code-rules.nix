# The `code-rules` flake check: nix/check-code.ts over a copy of the source.
# A flake's source has no Git history, and the checks ask Git which files
# there are, so the copy gets a commit of its own. check-baselines then has
# nothing to compare with; the code-rules workflow is where it does.
{
  pkgs,
  src,
  # cargo-losos-rules (losos-project/common).
  lososRules,
}:
pkgs.runCommand "code-rules"
  {
    nativeBuildInputs = [
      pkgs.bun
      pkgs.cargo
      pkgs.gitMinimal
      lososRules
    ];
  }
  ''
    export HOME=$TMPDIR CARGO_HOME=$TMPDIR/cargo
    cp -r ${src} tree && chmod -R u+w tree && cd tree
    git init --quiet
    git add --all --force
    git -c user.name=check -c user.email=check@localhost commit --quiet --message tree
    bun nix/check-code.ts HEAD
    touch $out
  ''
