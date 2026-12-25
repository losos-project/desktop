# What is on the host's network in the machines test (../machines.nix): a LosOS
# box, and the internet as far as a machine can tell.
{
  # A LosOS box on the host's LAN, as far as finding one goes: it answers
  # for its name and announces `_losos._tcp` over mDNS, with Avahi as boxes
  # before systemd-resolved did, and serves its admin pages and the
  # /setup/state.json every box has (../losos-boxes/box.nix is the same
  # stand-in).
  lanbox =
    { config, ... }:
    {
      services.avahi = {
        enable = true;
        openFirewall = true;
        publish = {
          enable = true;
          addresses = true;
        };
        extraServiceFiles.losos = ''
          <?xml version="1.0" standalone='no'?>
          <!DOCTYPE service-group SYSTEM "avahi-service.dtd">
          <service-group>
            <name replace-wildcards="yes">%h</name>
            <service>
              <type>_losos._tcp</type>
              <port>80</port>
              <txt-record>version=v0.4.0</txt-record>
            </service>
          </service-group>
        '';
      };
      services.nginx = {
        enable = true;
        virtualHosts.front = {
          default = true;
          locations."/".return = "200 'admin pages'";
        };
      };
      networking.firewall.allowedTCPPorts = [ 80 ];
    };

  # The internet as far as a machine can tell: the router whose DHCP hands
  # the host its address and resolver, that resolver, which places GNOME's
  # connectivity check here, and that check's page.
  internet =
    { config, pkgs, ... }:
    {
      networking.firewall.enable = false;
      services.dnsmasq = {
        enable = true;
        resolveLocalQueries = false;
        settings = {
          address = "/nmcheck.gnome.org/${config.networking.primaryIPAddress}";
          interface = "eth1";
          # Above the addresses the test gives the other nodes.
          dhcp-range = "192.168.1.100,192.168.1.200";
        };
      };
      systemd.services.nmcheck = {
        wantedBy = [ "multi-user.target" ];
        script = ''
          mkdir -p /srv
          echo "NetworkManager is online" > /srv/check_network_status.txt
          exec ${pkgs.python3}/bin/python3 -m http.server --directory /srv 80
        '';
      };
    };
}
