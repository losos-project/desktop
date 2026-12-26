# The encrypted DNS test's router (../encrypted-dns.nix): the network's DNS in
# plain text, over HTTPS and over TLS, and the connectivity check.
{ certs }:

{ config, pkgs, ... }:
{
  networking.firewall.enable = false;
  # The network's own DNS and DHCP, in plain text, and the address of
  # the connectivity check, which this router serves.
  services.dnsmasq = {
    enable = true;
    resolveLocalQueries = false;
    settings = {
      interface = "eth1";
      dhcp-range = "192.168.1.100,192.168.1.200";
      address = [
        "/printer.lan/192.168.1.50"
        "/nmcheck.gnome.org/${config.networking.primaryIPAddress}"
        "/test/192.168.1.77"
      ];
      log-queries = true;
    };
  };
  # DNS over HTTPS on 443 and DNS over TLS on 853, as public resolvers
  # serve them, each with answers of its own.
  services.coredns = {
    enable = true;
    config = ''
      https://.:443 {
        tls ${certs}/doh.pem ${certs}/doh.key
        template IN A test {
          answer "{{ .Name }} 60 IN A 10.0.0.42"
        }
      }
      tls://.:853 {
        tls ${certs}/doh.pem ${certs}/doh.key
        template IN A test {
          answer "{{ .Name }} 60 IN A 10.0.0.53"
        }
      }
    '';
  };
  # GNOME's connectivity check, answered as GNOME does or as a portal
  # would, by what /srv holds.
  systemd.services.nmcheck = {
    wantedBy = [ "multi-user.target" ];
    script = ''
      mkdir -p /srv
      echo "NetworkManager is online" > /srv/check_network_status.txt
      exec ${pkgs.python3}/bin/python3 -m http.server --directory /srv 80
    '';
  };
}
