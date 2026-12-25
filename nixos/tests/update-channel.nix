# Two releases and the channel that serves them, for update.nix's test: small
# files under the names a release's have, with the manifest signed. Version 2
# is signed by the key the machine trusts. Version 3 is signed by another,
# `vendorKeyring`, which the test puts in systemd's own keyring.
{
  pkgs,
  id,
  arch,
}:

rec {
  releases =
    pkgs.runCommand "losos-test-releases"
      {
        nativeBuildInputs = with pkgs.buildPackages; [
          gnupg
          xz
        ];
        outputs = [
          "out"
          "pubring"
          "vendorKeyring"
        ];
      }
      ''
        # release VERSION KEYRING
        release() {
          export GNUPGHOME=$(mktemp -d)
          gpg --batch --passphrase "" --quick-gen-key "release $1 (test)" ed25519 sign never
          gpg --batch --export > "$2"
          mkdir -p "$out/$1" && cd "$out/$1"
          number=$1
          for type in ${arch.usrVerity} ${arch.usr}; do
            head -c 1M /dev/urandom > "$type"
            number=$((number + 10))
            xz --stdout "$type" \
              > "${id}_$1_''${type}_00000000-0000-4000-8000-0000000000$number.raw.xz"
          done
          echo "UKI $1" > "${id}_$1_${arch.name}.efi"
          sha256sum -- ${id}_* > SHA256SUMS
          gpg --batch --detach-sign --output SHA256SUMS.gpg SHA256SUMS
        }
        release 2 $pubring
        release 3 $vendorKeyring
      '';

  # Serves /run/channel. A partition's image takes three seconds, so that a
  # command which does not wait for it is caught; and with /run/cut there the
  # connection breaks half way through one.
  serve = pkgs.writers.writePython3 "losos-test-channel" { } ''
    import os
    import time
    from functools import partial
    from http.server import HTTPServer, SimpleHTTPRequestHandler


    class Channel(SimpleHTTPRequestHandler):
        def copyfile(self, source, outputfile):
            data = source.read()
            if self.path.endswith(".xz"):
                time.sleep(3)
                if os.path.exists("/run/cut"):
                    data = data[:len(data) // 2]
            outputfile.write(data)


    handler = partial(Channel, directory="/run/channel")
    HTTPServer(("127.0.0.1", 8485), handler).serve_forever()
  '';
}
