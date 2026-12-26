# The certificate of a stand-in LosOS box as the box's tls.nix makes it, with
# state.json's fingerprint, made once at build time. For the tests whose box
# serves /setup/ itself (backup.nix, company.nix).
{ pkgs, boxName }:

pkgs.runCommand "testbox-certificate" { nativeBuildInputs = [ pkgs.openssl ]; } ''
  mkdir -p $out/setup
  openssl req -x509 -newkey rsa:2048 -sha256 -days 3650 -nodes \
    -keyout $out/box.key -out $out/box.crt \
    -subj "/CN=${boxName}/O=losos" \
    -addext "subjectAltName=DNS:${boxName},DNS:testbox,DNS:localhost,IP:127.0.0.1" \
    -addext "basicConstraints=critical,CA:TRUE" \
    -addext "keyUsage=critical,digitalSignature,keyCertSign"
  cp $out/box.crt $out/setup/losos-ca.crt
  hex=$(openssl x509 -in $out/box.crt -noout -fingerprint -sha256 | cut -d= -f2 | tr -d : | tr A-F a-f)
  printf '{"hostName":"testbox","fqdn":"${boxName}","certificate":{"fingerprint":"sha256:%s"}}' "$hex" > $out/setup/state.json
''
