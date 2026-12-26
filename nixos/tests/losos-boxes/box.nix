# A LosOS box as far as the losos-boxes test's desktop can tell
# (../losos-boxes.nix).
#
# A box's front vhost, with the one route a box serves before setup that
# tells it apart (setup.nix in the LosOS repository, abridged).
{ announce }:

{ config, lib, ... }:
{
  services.avahi = {
    enable = true;
    openFirewall = true;
    publish = {
      enable = true;
      addresses = true;
      workstation = true;
    };
    # configuration.nix in the LosOS repository, as a box announces it.
    extraServiceFiles = lib.optionalAttrs announce {
      losos = ''
        <?xml version="1.0" standalone='no'?>
        <!DOCTYPE service-group SYSTEM "avahi-service.dtd">
        <service-group>
          <name replace-wildcards="yes">%h</name>
          <service>
            <type>_losos._tcp</type>
            <port>80</port>
            <txt-record>txtvers=1</txt-record>
            <txt-record>version=v0.4.0</txt-record>
          </service>
        </service-group>
      '';
    };
  };
  services.nginx = {
    enable = true;
    virtualHosts.front = {
      default = true;
      locations."= /setup/state.json".return = "200 '${
        builtins.toJSON {
          inherit (config.networking) hostName;
          fqdn = "${config.networking.hostName}.local";
          address = "";
          tls = false;
          certificate = null;
        }
      }'";
      locations."/".return = "200 'admin pages'";
    };
  };
  networking.firewall.allowedTCPPorts = [ 80 ];
}
