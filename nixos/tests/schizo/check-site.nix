# The Tor Project's check.torproject.org in the schizo mode tests' internet
# (./internet.nix), which says whether it was asked from a Tor exit, and the
# authority its certificate is from, for the host to trust.
{ hostPkgs, webIp }:

let
  name = "check.torproject.org";
  # Good for a century: the test has no date of its own.
  files = hostPkgs.runCommand "check-site" { nativeBuildInputs = [ hostPkgs.openssl ]; } ''
    mkdir $out
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 36500 \
      -subj "/CN=LosOS test" -keyout ca.key -out $out/ca.pem
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
      -subj "/CN=${name}" -keyout $out/key.pem -out request.pem
    openssl x509 -req -in request.pem -CA $out/ca.pem -CAkey ca.key -days 36500 \
      -extfile <(echo "subjectAltName=DNS:${name}") -out $out/cert.pem
  '';
in
{
  authority = "${files}/ca.pem";

  module.services.nginx.virtualHosts.${name} = {
    onlySSL = true;
    sslCertificate = "${files}/cert.pem";
    # A key of the test's own, which protects nothing.
    sslCertificateKey = "${files}/key.pem";
    # The exits reach it from the internet's own address.
    locations."/api/ip".extraConfig = ''
      default_type application/json;
      if ($remote_addr = ${webIp}) { return 200 '{"IsTor":true,"IP":"$remote_addr"}'; }
      return 200 '{"IsTor":false,"IP":"$remote_addr"}';
    '';
  };
}
