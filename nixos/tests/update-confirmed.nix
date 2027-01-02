# A machine that is kept from newer releases says so. The signing that docs.yml
# does every day (tools/sign-newest.ts) and the program on the machine
# (update-confirmed-watch.nix) both run in the build sandbox, against one HTTPS
# server on 127.0.0.1 that stands in for GitHub and for the site.
{ pkgs }:

let
  inherit (pkgs) lib;

  keys = pkgs.runCommand "test-newest-keys" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir -p $out/public
    for name in release stranger; do
      openssl genpkey -algorithm ed25519 -out $out/$name.key
    done
    openssl pkey -in $out/release.key -pubout -out $out/public/release-signing.pem
  '';

  # Without the tests' own dependencies: the two files need none.
  source = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.unions [
      ../../tools/sign-newest.ts
      ../../website/release-index.js
    ];
  };

  watch =
    version:
    lib.getExe (
      import ../modules/update-confirmed-watch.nix { inherit lib pkgs; } {
        inherit version;
        id = "os";
        days = 7;
        followed = "channel=$(cat channel)";
        labels = "cat labels";
        index = "https://localhost:8443/updates/{channel}/x86_64/index";
        releaseSigned = pkgs.callPackage ../pkgs/losos-release-signed.nix {
          keys = [ "${keys}/public/release-signing.pem" ];
        };
      }
    );
in
pkgs.runCommand "update-confirmed-check"
  {
    nativeBuildInputs = with pkgs; [
      bun
      curl
      libfaketime
      openssl
      python3
    ];
  }
  ''
    export HOME=$PWD STATE_DIRECTORY=$PWD/state RUNTIME_DIRECTORY=$PWD/run
    openssl req -x509 -newkey ed25519 -nodes -subj /CN=localhost \
      -addext subjectAltName=DNS:localhost -keyout tls.key -out tls.crt 2> /dev/null
    export CURL_CA_BUNDLE=$PWD/tls.crt NODE_EXTRA_CA_CERTS=$PWD/tls.crt
    mkdir -p www/repos/o/r www/updates state run
    python3 ${./update-confirmed/serve.py} 2> server.log &
    curl --silent --retry 20 --retry-connrefused --retry-delay 1 https://localhost:8443/ > /dev/null

    # publish KEY TAG VERSION...: the releases there are, newest first.
    publish() {
      python3 ${./update-confirmed/releases.py} "$@"
      for manifest in www/*/SHA256SUMS-x86_64; do
        openssl pkeyutl -sign -inkey "$key" -rawin -in "$manifest" -out "$manifest.sig"
      done
    }
    sign() {
      rm -rf signed
      GITHUB_API_URL=https://localhost:8443 GITHUB_REPOSITORY=o/r LOSOS_RELEASE_KEY=$(cat "$1") \
        bun ${source}/tools/sign-newest.ts ${keys}/public signed
    }
    site() { rm -rf www/updates && cp -r signed www/updates; }
    # says PROGRAM DAYS TEXT: what the program says that many days from now. It
    # may not write to /tmp on a machine.
    says() {
      TMPDIR=/nowhere faketime -f "+$2d" "$1" once > said 2> why || { cat said why; exit 1; }
      grep -q "^$3" said || { cat said why; echo "expected: $3" >&2; exit 1; }
    }
    day() { date --utc --date="$1 days ago" +%Y%m%d; }

    older=$(day 30).120000
    ${lib.getExe pkgs.gnused} "s/20000101\.120000/$older/" ${watch "20000101.120000"} > older
    newer=$(day 20).120000
    ${lib.getExe pkgs.gnused} "s/20000101\.120000/$newer/" ${watch "20000101.120000"} > newer
    chmod +x older newer
    echo nightly > channel
    printf '\n_empty\nos_%s\nos_%s\n' "$older" "$older" > labels

    key=${keys}/release.key
    publish "nightly-$(day 30)T1200" "$older" "yearly-$(day 30)T1200" "$older"
    sign ${keys}/release.key
    site
    says ./older 0 "Known to be the newest"
    says ./older 6 "Known to be the newest"
    cp -r signed frozen

    # The site goes on with what it said then, or says nothing at all.
    says ./older 8 "Not confirmed to be the newest"
    rm -r www/updates
    says ./older 8 "Not confirmed to be the newest"

    # As the service runs it, it waits after a failed check and does not end.
    if timeout 5 ./older; then exit 1; else [ $? = 124 ]; fi

    # A newer one is out. What the site says counts once it is installed, be it
    # before or after the restart into it.
    publish "nightly-$(day 20)T1200" "$newer" "nightly-$(day 30)T1200" "$older" "yearly-$(day 30)T1200" "$older"
    sleep 1
    sign ${keys}/release.key
    grep -q "^version $newer" signed/nightly/x86_64/newest
    grep -q "^version $older" signed/yearly/x86_64/newest
    site
    before=$(cat state/confirmed)
    says ./older 0 "Known to be the newest"
    grep -q "Version $newer is out" why
    [ "$before" = "$(cat state/confirmed)" ]
    echo "os_$newer" >> labels
    says ./older 0 "Known to be the newest"
    [ "$before" -lt "$(cat state/confirmed)" ]

    # An old answer sent again does not turn the time back.
    after=$(cat state/confirmed)
    rm -rf www/updates && cp -r frozen www/updates
    says ./older 0 "Known to be the newest"
    [ "$after" = "$(cat state/confirmed)" ]

    # Nor does another channel's answer count, or one that a stranger signed.
    rm state/confirmed
    cp frozen/yearly/x86_64/* www/updates/nightly/x86_64/
    says ./older 0 "Not confirmed"
    grep -q "not about the channel nightly" why
    site
    openssl pkeyutl -sign -inkey ${keys}/stranger.key -rawin -in signed/nightly/x86_64/newest \
      -out www/updates/nightly/x86_64/newest.sig
    says ./older 0 "Not confirmed"

    # Once the newer one has run here, the older one says what it is.
    site
    says ./newer 0 "Known to be the newest"
    says ./older 0 "Older than version $newer"

    # Nothing is signed with a key the systems do not know, or for a release
    # that the release key did not sign.
    if sign ${keys}/stranger.key; then exit 1; fi
    [ ! -e signed ]
    key=${keys}/stranger.key
    publish "nightly-$(day 20)T1200" "$newer"
    if sign ${keys}/release.key; then exit 1; fi
    [ ! -e signed ]
    touch $out
  ''
