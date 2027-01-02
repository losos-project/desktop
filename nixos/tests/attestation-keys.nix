# A certificate authority in place of GitHub's, for the tests of release
# attestations: `attest MANIFEST [NAME=VALUE ...]` writes what GitHub would
# answer about a release (attestation.py), and `attested ADDRESSES` is the
# check of it (pkgs/losos-release-attested.nix) that trusts this authority.
{ pkgs, losos-attestation-check }:

let
  # `signer` and `authority` are GitHub's two certificates, below `root`
  # through `middle`. The others are each wrong in one way.
  keys = pkgs.runCommand "test-attestation-keys" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir $out && cd $out
    new() { openssl ecparam -genkey -noout -name "$2" -out "$1.key"; }
    root() {
      new "$1" secp384r1
      openssl req -x509 -new -key "$1.key" -subj "/CN=$1" -days 3650 -out "$1.crt" \
        -addext keyUsage=critical,keyCertSign
    }
    # NAME ISSUER CURVE EXTENSIONS [the dates it is good for]
    below() {
      new "$1" "$3"
      openssl req -new -key "$1.key" -subj "/CN=$1" |
        openssl x509 -req -CA "$2.crt" -CAkey "$2.key" -sha384 -out "$1.crt" \
          -extfile <(printf '%b' "$4") "''${@:5}"
    }
    code="keyUsage=critical,digitalSignature\nextendedKeyUsage=codeSigning\nbasicConstraints=critical,CA:FALSE"
    time="keyUsage=critical,digitalSignature\nextendedKeyUsage=critical,timeStamping\nbasicConstraints=critical,CA:FALSE"
    us="subjectAltName=URI:https://releases.example"
    root root
    root stranger
    below middle root secp384r1 "basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign" -days 3000
    below signer middle prime256v1 "$code\n$us" -days 300
    below authority middle secp384r1 "$time" -days 300
    below other-signer middle prime256v1 "$code\nsubjectAltName=URI:https://pages.example" -days 300
    below old-signer middle prime256v1 "$code\n$us" -not_before 20200101000000Z -not_after 20210101000000Z
    below timer middle prime256v1 "$time\n$us" -days 300
    below strange-signer stranger prime256v1 "$code\n$us" -days 300
    below strange-authority stranger secp384r1 "$time" -days 300
    cat middle.crt authority.crt strange-authority.crt stranger.crt > between.crt
    cat > ts.cnf <<'EOF'
    [tsa]
    default_tsa = ours
    [ours]
    serial = /build/serial
    signer_digest = sha384
    default_policy = 1.2.3.4
    digests = sha256
    EOF
  '';

  # As the releases of a repository that GitHub knows by the number 42.
  policy = {
    roots = "${keys}/root.crt";
    # An image from before the certificates in use now.
    certificates = "${keys}/signer.crt";
    signer = "https://releases.example";
    kind = "https://in-toto.io/attestation/release/";
    repositoryId = "42";
    manifest = "SHA256SUMS-x86_64";
  };
in
{
  attest = pkgs.writeShellScript "attest" ''
    PATH=${pkgs.lib.makeBinPath [ pkgs.openssl ]} \
      exec ${pkgs.lib.getExe pkgs.python3} ${./attestation.py} ${keys} "$@"
  '';

  attested =
    addresses:
    pkgs.callPackage ../pkgs/losos-release-attested.nix {
      inherit losos-attestation-check;
      policy = policy // {
        inherit addresses;
      };
    };
}
