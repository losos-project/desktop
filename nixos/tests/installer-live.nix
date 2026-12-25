# The installer's live update without a VM or a registry: the bundle CI
# publishes (installer-live-bundle.nix), made from a small closure, and the
# medium's own script (losos-installer-livepatch.nix) taking it into an empty
# store, once it is signed as CI signs it, and refusing it otherwise. The
# script's `oras` hands it that bundle.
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

  # The registry: the files of $BUNDLE, each under a digest that is its name.
  oras = pkgs.writeShellScriptBin "oras" ''
    set -e
    case "$1 $2" in
      "manifest fetch")
        [ "$3" = registry.test/live:nightly-x86_64 ]
        ls "$BUNDLE" | ${pkgs.lib.getExe pkgs.jq} --raw-input --null-input '{layers: [
          inputs | {digest: ., annotations: {"org.opencontainers.image.title": .}}
        ]}'
        ;;
      "blob fetch")
        [ "$3 ''${5%@*}" = "--output registry.test/live" ]
        cp "$BUNDLE/''${5#*@}" "$4"
        ;;
      *) exit 1 ;;
    esac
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

  # A release key of the test's own, and the medium's check on it.
  releaseKey = pkgs.runCommand "release-key" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir $out
    openssl genpkey -algorithm ed25519 -out $out/private.pem
    openssl pkey -in $out/private.pem -pubout -out $out/public.pem
  '';
  releaseSigned = pkgs.callPackage ../pkgs/losos-release-signed.nix {
    keys = [ "${releaseKey}/public.pem" ];
  };
in
pkgs.runCommand "installer-live-check"
  {
    nativeBuildInputs = [
      pkgs.gnupg
      pkgs.jq
      pkgs.nix
      pkgs.openssl
    ];
  }
  ''
    # The sandbox has no writable /run or /etc, and its store is not the
    # medium's.
    sed -e "s|/run/losos-installer|$PWD/run|g" -e "s|/etc/systemd|$PWD|g" -e "s|/etc/losos|$PWD|g" \
      ${pkgs.lib.getExe livepatch} > livepatch
    export NIX_STATE_DIR=$PWD/state NIX_REMOTE=$PWD/medium
    mkdir run medium

    # The key the medium trusts, and one it does not.
    for key in update other; do
      mkdir -m 700 $key
      gpg --homedir $key --batch --passphrase "" --quick-gen-key "$key (test)" ed25519 sign never
    done
    gpg --homedir update --batch --export > import-pubring.pgp

    # This medium carries the release key too.
    ln -s ${pkgs.lib.getExe releaseSigned} release-signed

    # Makes $BUNDLE as CI publishes it, its manifest changed by the jq
    # program $2 and signed with the key $3.
    publish() {
      export BUNDLE=$PWD/$1
      mkdir "$BUNDLE"
      cp ${bundle}/export.nar.zst "$BUNDLE"
      jq "$2" ${bundle}/manifest.json > "$BUNDLE/manifest.json"
      gpg --homedir "$3" --batch --detach-sign --output "$BUNDLE/manifest.json.gpg" "$BUNDLE/manifest.json"
      openssl pkeyutl -sign -inkey ${releaseKey}/private.pem -rawin -in "$BUNDLE/manifest.json" -out "$BUNDLE/manifest.json.sig"
    }
    untouched() {
      [ ! -e run/session.env ] && [ ! -e medium/nix/store ] && [ ! -e run/livepatch-work ]
    }
    refused() {
      bash livepatch check
      [ ! -e run/livepatch-offer.json ]
      bash livepatch apply
      untouched
    }

    echo "== a bundle from before manifests were signed"
    publish unsigned . update
    rm "$BUNDLE/manifest.json.gpg"
    refused

    echo "== signed with another key"
    publish other-key . other
    refused

    echo "== without the release key's signature, or with another's"
    publish no-release-key . update
    rm "$BUNDLE/manifest.json.sig"
    refused
    head -c 64 /dev/zero > "$BUNDLE/manifest.json.sig"
    refused

    echo "== a manifest changed after it was signed"
    publish manifest . update
    sed -i 's|/bin/hello|/bin/other|' "$BUNDLE/manifest.json"
    refused

    echo "== another channel's or architecture's bundle under this one's tag"
    publish channel '.channel = "weekly"' update
    refused
    publish arch '.arch = "aarch64"' update
    refused

    echo "== no newer than the medium"
    publish old '.version = "1"' update
    refused

    echo "== an archive changed after its manifest was signed"
    publish archive . update
    chmod +w "$BUNDLE/export.nar.zst"
    echo >> "$BUNDLE/export.nar.zst"
    bash livepatch check
    [ -e run/livepatch-offer.json ]
    if bash livepatch apply; then exit 1; fi
    untouched

    echo "== the bundle as published"
    publish good . update
    bash livepatch check
    jq -e '.current == "1" and .version == "2"' run/livepatch-offer.json
    bash livepatch apply

    grep -qxF 'DERISK=${hello}/bin/derisk' run/session.env
    grep -qxF 'BACKEND=${hello}/bin/hello' run/session.env
    nix-store --query --requisites ${hello} | sort > imported
    diff <(sort ${pkgs.closureInfo { rootPaths = [ hello ]; }}/store-paths) imported
    nix-store --verify --check-contents
    touch $out
  ''
