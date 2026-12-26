# The internet of the schizo mode test (../schizo.nix): the router whose
# DHCP hands the host its address and resolver, that resolver, which knows
# web.test, a web server past it that answers with the address that asked,
# and the Tor network, whose exits reach that server from its own address.
{
  webIp,
  network,
  relay,
  relays,
}:

{ lib, pkgs, ... }:
{
  networking.firewall.enable = false;
  # The exits resolve through the same dnsmasq.
  networking.nameservers = [ "127.0.0.1" ];
  services.dnsmasq = {
    enable = true;
    resolveLocalQueries = false;
    settings = {
      address = [
        "/web.test/${webIp}"
        "/torproject.org/${webIp}"
      ];
      interface = [
        "eth1"
        "lo"
      ];
      dhcp-range = "192.168.1.100,192.168.1.200";
    };
  };
  services.nginx = {
    enable = true;
    virtualHosts.web = {
      default = true;
      locations."/".return = "200 '$remote_addr\\n'";
    };
  };

  users.users.tor-test = {
    isSystemUser = true;
    group = "tor-test";
  };
  users.groups.tor-test = { };
  systemd.services =
    lib.mapAttrs' (
      name: r:
      lib.nameValuePair "tor-${name}" {
        wantedBy = [ "multi-user.target" ];
        after = [ "network-online.target" ];
        wants = [ "network-online.target" ];
        serviceConfig = {
          User = "tor-test";
          StateDirectory = "tor-test/${name}";
          StateDirectoryMode = "0700";
          ExecStartPre = lib.optional r.authority "+${pkgs.writeShellScript "tor-auth-keys" ''
            cp -rT ${network}/auth /var/lib/tor-test/${name}
            chown -R tor-test:tor-test /var/lib/tor-test/${name}
            chmod -R u+w,go-rwx /var/lib/tor-test/${name}
          ''}";
          ExecStart = "${lib.getExe pkgs.tor} -f ${
            pkgs.writeText "${name}.torrc" (relay name r.port r.authority)
          }";
        };
      }
    ) relays
    // {
      # The web server's address, on lo. Not networking.interfaces.lo,
      # which the test framework's own interfaces override.
      web-address = {
        wantedBy = [ "multi-user.target" ];
        before = [
          "nginx.service"
          "dnsmasq.service"
        ];
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
        };
        path = [ pkgs.iproute2 ];
        script = "ip addr replace ${webIp}/32 dev lo";
      };
    };
}
