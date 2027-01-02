# losos-update-source hands sysupdate a manifest only when GitHub attested it
# (update-serve.nix, losos-release-attested.nix). As update-source.nix does,
# this runs the real script in the build sandbox against an HTTPS server on
# 127.0.0.1, here with a certificate authority of its own in place of GitHub's.
# GitHub's real attestations are in src/losos-attestation's tests.
{ pkgs, losos-attestation-check }:

let
  inherit (pkgs) lib;

  attestation = import ./attestation-keys.nix { inherit pkgs losos-attestation-check; };

  attested = attestation.attested [
    "https://localhost:8443/site/{digest}.json"
    "https://localhost:8443/github/sha256:{digest}"
  ];

  serve = lib.getExe (
    import ../modules/update-serve.nix
      {
        inherit lib pkgs;
        current = "channel=nightly";
      }
      {
        list = null;
        index = "https://localhost:8443/{channel}/index";
        # The release key's check is update-source.nix's to test.
        releaseSigned = pkgs.writeShellScriptBin "signed" "exit 0";
        releaseAttested = attested;
      }
  );
in
pkgs.runCommand "update-attested-check"
  {
    nativeBuildInputs = with pkgs; [
      curl
      openssl
      python3
    ];
  }
  ''
    openssl req -x509 -newkey ed25519 -nodes -subj /CN=localhost \
      -addext subjectAltName=DNS:localhost -keyout tls.key -out tls.crt 2> /dev/null
    export CURL_CA_BUNDLE=$PWD/tls.crt
    mkdir -p www/nightly www/site www/github
    cat > server.py <<'PYTHON'
    import functools, http.server, ssl
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory="www")
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 8443), handler)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain("tls.crt", "tls.key")
    server.socket = context.wrap_socket(server.socket, server_side=True)
    server.serve_forever()
    PYTHON
    python3 server.py 2> server.log &
    curl --silent --retry 20 --retry-connrefused --retry-delay 1 https://localhost:8443/ > /dev/null

    echo "0123  os_1_x86_64.efi" > www/sums
    echo signature > www/sig
    echo "SHA256SUMS 22 https://localhost:8443/sums" > www/nightly/index
    echo "SHA256SUMS.sig 10 https://localhost:8443/sig" >> www/nightly/index
    digest=$(sha256sum www/sums | cut -d " " -f 1)
    site=www/site/$digest.json github=www/github/sha256:$digest

    attest() { ${attestation.attest} www/sums "$@" 2> attest.log || { cat attest.log >&2; exit 1; }; }
    ask() { printf 'GET /SHA256SUMS HTTP/1.1\r\n\r\n' | ${serve} > answer 2> log; }
    served() {
      ask
      grep -q '^HTTP/1.1 200 OK' answer || { cat answer log; echo "refused: $1" >&2; exit 1; }
      sed '1,/^\r$/d' answer | cmp - www/sums
    }
    refused() {
      ask
      grep -q '^HTTP/1.1 502' answer || { cat answer log; echo "served: $1" >&2; exit 1; }
      if grep -q os_1_x86_64 answer; then echo "a refused manifest was sent" >&2; exit 1; fi
      grep -q "$2" log || { cat log; echo "no reason in the journal: $1" >&2; exit 1; }
      echo "refused, $1"
    }

    refused "no attestation anywhere" "No attestation of this release"
    attest > "$site"
    served "the site has it"
    mv "$site" "$github"
    served "only GitHub has it"
    attest repository=7 > "$site"
    served "the site's is wrong and GitHub's right"
    rm "$github"

    wrong() {
      attest "$2" > "$site"
      refused "$1" "$3"
    }
    wrong "another repository's release" repository=7 "another repository's"
    wrong "another release's files" sha256=$(printf '0%.0s' {1..64}) "does not name"
    wrong "another file of the release" name=os_1_x86_64.efi "does not name"
    wrong "not about a release" kind=https://slsa.dev/provenance/v1 "not one of a release"
    wrong "changed after it was signed" changed=yes "not signed by GitHub"
    wrong "signed for something else of GitHub's" signer=other-signer "not signed by GitHub"
    wrong "signed after the certificate ended" signer=old-signer "not signed by GitHub"
    wrong "signed with a certificate for timestamps" signer=timer "not signed by GitHub"
    wrong "signed by a stranger" signer=strange-signer "not signed by GitHub"
    wrong "timed by a stranger" authority=strange-authority "not GitHub's"
    wrong "the time of another signature" stamped=other "not GitHub's"
    echo "<html>" > "$site"
    refused "not an attestation" "cannot be read"
    touch $out
  ''
