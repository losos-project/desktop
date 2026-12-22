# The installer's live update without a VM or a registry: the bundle CI
# publishes (installer-live-bundle.nix), made from a small closure, and the
# medium's own script (losos-installer-livepatch.nix) taking it into an empty
# store. The script's `oras` hands it that bundle.
{ pkgs }:

let
  inherit (pkgs) hello;

  bundle = pkgs.callPackage ../pkgs/installer-live-bundle.nix {
    version = "2";
    channel = "nightly";
    installerToplevel = hello;
    derisk = hello;
    backend = "${hello}/bin/hello";
  };

  oras = pkgs.writeShellScriptBin "oras" ''
    [ "$1 $2 $3" = "pull registry.test/live:nightly-x86_64 -o" ]
    cp ${bundle}/* "$4"
  '';

  livepatch = pkgs.callPackage ../pkgs/losos-installer-livepatch.nix {
    pkgs = pkgs // {
      inherit oras;
    };
    configJson = pkgs.writeText "installer-live.json" (
      builtins.toJSON {
        repository = "registry.test/live";
        version = "1";
        channel = "nightly";
        arch = "x86_64";
      }
    );
  };
in
pkgs.runCommand "installer-live-check"
  {
    nativeBuildInputs = [ pkgs.nix ];
  }
  ''
    # The sandbox has no writable /run, and its store is not the medium's.
    sed "s|/run/losos-installer|$PWD/run|g" ${pkgs.lib.getExe livepatch} > livepatch
    export NIX_STATE_DIR=$PWD/state NIX_REMOTE=$PWD/medium
    mkdir run medium

    bash livepatch apply

    grep -qxF 'DERISK=${hello}/bin/derisk' run/session.env
    grep -qxF 'BACKEND=${hello}/bin/hello' run/session.env
    nix-store --query --requisites ${hello} | sort > imported
    diff <(sort ${pkgs.closureInfo { rootPaths = [ hello ]; }}/store-paths) imported
    nix-store --verify --check-contents
    touch $out
  ''
