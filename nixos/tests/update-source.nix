# losos-update-source hands sysupdate a manifest only when the release key
# signed it (update-serve.nix, losos-release-signed.nix). The real script runs
# in the build sandbox against a stand-in for GitHub: an HTTPS server on
# 127.0.0.1 with the channel's index, as website/release-index.js writes it.
{ pkgs }:

let
  inherit (pkgs) lib;

  # Made with the commands docs/provisioning/release-key/ gives. `stranger`
  # is a key no release may be signed with, `next` one that is taking over.
  keys = pkgs.runCommand "test-release-keys" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir $out
    for name in release next stranger; do
      openssl genpkey -algorithm ed25519 -out $out/$name.key
      openssl pkey -in $out/$name.key -pubout -out $out/$name.pem
    done
  '';

  site = "https://localhost:8443/{channel}/index";
  serve = serveWith site null;
  serveWith =
    index: list: releaseKeys:
    lib.getExe (
      import ../modules/update-serve.nix
        {
          inherit lib pkgs;
          current = "channel=nightly";
        }
        {
          inherit index list;
          downloads = "https://localhost:8443/{channel}-";
          # update-attested.nix tests that one.
          releaseAttested = null;
          releaseSigned =
            if releaseKeys == [ ] then
              null
            else
              pkgs.callPackage ../pkgs/losos-release-signed.nix { keys = releaseKeys; };
        }
    );
  trusted = [
    "${keys}/release.pem"
    "${keys}/next.pem"
  ];
  signed = serve trusted;
  # Beside the site, the list of signed releases (update-newest.nix).
  both = serveWith site "https://localhost:8443/list" trusted;
  # The same with a site that takes the connection and never answers.
  silent = serveWith "https://localhost:8444/index" "https://localhost:8443/list" trusted;
in
pkgs.runCommand "update-source-check"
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
    mkdir -p www/nightly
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

    # A release whose manifest KEY signed, or none did when it is empty.
    release() {
      echo "0123  os_1_x86_64.efi" > www/SHA256SUMS-x86_64
      echo "SHA256SUMS 22 https://localhost:8443/SHA256SUMS-x86_64" > www/nightly/index
      echo "SHA256SUMS.gpg 3 https://localhost:8443/SHA256SUMS-x86_64.gpg" >> www/nightly/index
      echo gpg > www/SHA256SUMS-x86_64.gpg
      if [ -n "$1" ]; then
        openssl pkeyutl -sign -inkey "$1" -rawin \
          -in www/SHA256SUMS-x86_64 -out www/SHA256SUMS-x86_64.sig
        echo "SHA256SUMS.sig 64 https://localhost:8443/SHA256SUMS-x86_64.sig" >> www/nightly/index
      fi
    }
    ask() { printf 'GET /%s HTTP/1.1\r\n\r\n' "$2" | "$1" > answer; }
    served() {
      ask "$@"
      grep -q '^HTTP/1.1 200 OK' answer || { cat answer; echo "$2 was not served: $3" >&2; exit 1; }
    }
    refused() {
      ask "$@"
      grep -q '^HTTP/1.1 502' answer || { cat answer; echo "$2 was served: $3" >&2; exit 1; }
      if grep -q os_1_x86_64 answer; then echo "a refused manifest was sent" >&2; exit 1; fi
    }

    for key in release next; do
      release ${keys}/$key.key
      served ${signed} SHA256SUMS "signed by $key"
      sed '1,/^\r$/d' answer | cmp - www/SHA256SUMS-x86_64
    done
    served ${signed} SHA256SUMS.gpg "sysupdate's own signature"

    echo "4567  os_1_x86_64.efi" > www/SHA256SUMS-x86_64
    refused ${signed} SHA256SUMS "changed after it was signed"
    release ${keys}/stranger.key
    refused ${signed} SHA256SUMS "signed by a stranger"
    release ""
    refused ${signed} SHA256SUMS "not signed"

    # A line of the index may name a second URL, whose body is a whole answer.
    printf 'HTTP/1.1 200 OK\r\nContent-Length: 22\r\n\r\n4567  os_1_x86_64.efi\n' > www/answer
    for name in SHA256SUMS SHA256SUMS.sig; do
      release ${keys}/release.key
      sed -i "/^$name /s|$| https://localhost:8443/answer|" www/nightly/index
      refused ${signed} SHA256SUMS "with a second URL for $name"
    done

    # The list's newest release is VERSION, signed with KEY, in CHANNEL.
    listed() {
      mkdir -p www/list/nightly "www/$3-$1"
      base=https://localhost:8443/$3-$1
      echo "0123  os_$1_x86_64.efi" > "www/$3-$1/SHA256SUMS-x86_64"
      openssl pkeyutl -sign -inkey "$2" -rawin \
        -in "www/$3-$1/SHA256SUMS-x86_64" -out "www/$3-$1/SHA256SUMS-x86_64.sig"
      {
        echo "SHA256SUMS 22 $base/SHA256SUMS-x86_64"
        echo "SHA256SUMS.sig 64 $base/SHA256SUMS-x86_64.sig"
      } > www/list/nightly/index
    }
    serves() {
      served ${both} SHA256SUMS "$2"
      grep -q "os_$1_x86_64.efi" answer || { cat answer; echo "not version $1: $2" >&2; exit 1; }
    }
    release ${keys}/release.key
    serves 1 "the list is down"
    listed 2 ${keys}/release.key nightly
    serves 2 "the list has a newer release"
    listed 10 ${keys}/next.key nightly
    serves 10 "the newer version has more digits"
    listed 0 ${keys}/release.key nightly
    serves 1 "the list is behind"
    listed 2 ${keys}/stranger.key nightly
    serves 1 "the list's release is a stranger's"
    listed 2 ${keys}/release.key weekly
    serves 1 "the list's release is another channel's"
    listed 2 ${keys}/release.key nightly
    release ""
    serves 2 "the site's release is not signed"
    rm www/nightly/index
    serves 2 "the site is down"
    python3 -c 'import signal, socket; quiet = socket.create_server(("127.0.0.1", 8444)); signal.pause()' &
    until (: < /dev/tcp/127.0.0.1/8444) 2> /dev/null; do sleep 0.1; done
    SECONDS=0
    served ${silent} SHA256SUMS "the site does not answer"
    [ "$SECONDS" -lt 45 ] || { echo "sysupdate gave up: $SECONDS seconds" >&2; exit 1; }
    listed 2 ${keys}/stranger.key nightly
    refused ${both} SHA256SUMS "a stranger's, with the site down"
    rm www/list/nightly/index
    refused ${both} SHA256SUMS "both are down"

    release ${keys}/release.key
    # An image without a release key leaves it to sysupdate's GPG check.
    served ${serve [ ]} SHA256SUMS "to an image without a key"
    touch $out
  ''
