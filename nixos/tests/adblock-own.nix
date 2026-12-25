# Block lists, exceptions and DNS servers of one's own (adblock-own.nix,
# docs/adblock.md). alice, an administrator, adds and removes each with
# losos-adblock, the update downloads her list, and the domain list the
# forwarder reads follows. bob, whom polkit does not allow, changes nothing.
#
# The forwarder itself is encrypted-dns.nix's to test: this node says the
# network machine runs it, so the host only makes the list.
{ pkgs, ... }:

let
  # A CA the host trusts, and a certificate from it for the list's server.
  certs = pkgs.runCommand "adblock-own-test-certs" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir $out
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
      -keyout ca.key -out $out/ca.pem -days 3650 -subj /CN=test-ca
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
      -keyout $out/lists.key -out lists.csr -subj /CN=lists.test
    printf 'subjectAltName=DNS:lists.test\n' > ext
    openssl x509 -req -in lists.csr -CA $out/ca.pem -CAkey ca.key -CAcreateserial \
      -out $out/lists.pem -days 3650 -extfile ext
    chmod 644 $out/*.key
  '';
in
{
  name = "losos-desktop-adblock-own";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [
        ../modules/adblock.nix
        ../modules/adblock-own.nix
        ../modules/admin-call.nix
      ];
      options.losos.machines.network.enable = lib.mkEnableOption "the network machine";

      config = {
        nixpkgs.overlays = [ (import ../pkgs) ];

        losos.machines.network.enable = true;
        losos.adblock.lists = lib.mkForce [ "/etc/losos-adblock/test-list" ];
        environment.etc."losos-adblock/test-list".text = "||ads.test^\n||shop.test^\n";

        users.users.alice = {
          isNormalUser = true;
          extraGroups = [ "wheel" ];
        };
        users.users.bob.isNormalUser = true;
        # No agent is there to ask alice for her password (admin-call.nix has
        # that half), so polkit takes her word.
        security.polkit.extraConfig = ''
          polkit.addRule(function (action, subject) {
            if (action.id === "org.losos.admin-call.losos-adblock" && subject.user === "alice") {
              return polkit.Result.YES;
            }
            return polkit.Result.NOT_HANDLED;
          });
        '';

        security.pki.certificateFiles = [ "${certs}/ca.pem" ];
        networking.hosts."127.0.0.1" = [ "lists.test" ];
        services.nginx = {
          enable = true;
          virtualHosts."lists.test" = {
            onlySSL = true;
            sslCertificate = "${certs}/lists.pem";
            sslCertificateKey = "${certs}/lists.key";
            root = pkgs.writeTextDir "mine.txt" "||mine.test^\n";
          };
        };
      };
    };

  testScript = ''
    state = "/var/lib/losos-adblock"

    # With input that stays open and says nothing, as a terminal's does.
    machine.succeed("mkfifo /run/typing")

    def alice(command):
        return machine.succeed(
            f"timeout 300 runuser -u alice -- losos-adblock {command} 2>&1 <> /run/typing"
        )

    def blocked(name):
        return machine.execute(f"losos-adblock check {name}")[0] == 0

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("nginx.service")
    machine.succeed("systemctl start losos-adblock-update.service")
    assert blocked("ads.test") and blocked("shop.test")

    with subtest("an exception unblocks a domain at once"):
        assert "shop.test" in alice("allow add Shop.test")
        assert blocked("ads.test") and not blocked("shop.test")
        machine.succeed(f"test $(stat -c %U:%a {state}/allow) = losos-adblock:644")

    with subtest("a list is downloaded, and one that is not there says so"):
        output = alice("list add https://lists.test/mine.txt")
        assert "https://lists.test/mine.txt\n" in output, output
        assert blocked("mine.test") and blocked("ads.test") and not blocked("shop.test")
        output = alice("list add https://lists.test/none.txt")
        assert "https://lists.test/none.txt (not downloaded)" in output, output
        assert blocked("mine.test")

    with subtest("a server is asked in place of the OS's, whatever the mode"):
        alice("server add tls://dns.test 10.0.0.53")
        machine.succeed("systemctl start losos-adblock-encrypted-dns@strict.service")
        status = alice("encrypted-dns status").splitlines()
        assert status[0] == "strict" and len(status) == 2 and "tls://dns.test" in status[1], status

    with subtest("someone polkit does not allow changes nothing"):
        output = machine.fail("runuser -u bob -- losos-adblock allow add ads.test 2>&1")
        assert "an administrator has to authenticate" in output, output
        assert blocked("ads.test")

    with subtest("what cannot work is refused before anyone is asked"):
        for command in ["list add http://lists.test/mine.txt", "server add tls://dns.test", "allow add com"]:
            output = machine.fail(f"runuser -u bob -- losos-adblock {command} 2>&1")
            assert "authenticate" not in output, output

    with subtest("everything can be taken back"):
        alice("list remove https://lists.test/mine.txt")
        alice("allow remove shop.test")
        alice("server remove tls://dns.test")
        assert blocked("shop.test") and not blocked("mine.test")
        assert "dns.test" not in alice("encrypted-dns status")
  '';
}
