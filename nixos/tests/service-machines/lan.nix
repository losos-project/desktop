# The service machines test's LAN (../service-machines.nix).
#
# The LAN's router: DHCP, DNS for a few names, and a web server with a
# page and a file to fetch.
{ config, pkgs, ... }:
{
  networking.firewall.enable = false;
  services.dnsmasq = {
    enable = true;
    resolveLocalQueries = false;
    settings = {
      address = [
        "/web.lan/${config.networking.primaryIPAddress}"
        "/ads.example/${config.networking.primaryIPAddress}"
      ];
      interface = "eth1";
      dhcp-range = "192.168.1.100,192.168.1.200";
    };
  };
  systemd.services.web = {
    wantedBy = [ "multi-user.target" ];
    script = ''
      mkdir -p /srv
      echo "hello from the LAN" > /srv/index.html
      head -c 20M /dev/urandom > /srv/big
      sha256sum /srv/big | cut -d' ' -f1 > /srv/big.sha256
      exec ${pkgs.python3}/bin/python3 -m http.server --directory /srv 80
    '';
  };
}
