# A phone on the same network (modules/phones.nix, docs/phones.md): it is found
# over mDNS, pairs with the same code on both, sees how the computer is, locks
# it and sends it a file, and nothing connects once it is forgotten.
#
# The phone is a stand-in (phones/phone.py) that speaks KDE Connect's protocol
# as LosOS Connect does on an iPhone, and announces itself with Avahi.
{ ... }:

let
  id = "0123456789abcdef0123456789abcdef";
  port = 1716;
in
{
  name = "losos-desktop-phones";

  node.pkgsReadOnly = false;

  nodes.phone =
    { lib, pkgs, ... }:
    {
      services.avahi = {
        enable = true;
        openFirewall = true;
        settings.publish = {
          disable-publishing = false;
          publish-addresses = true;
        };
        extraServiceFiles.connect = ''
          <?xml version="1.0" standalone='no'?>
          <!DOCTYPE service-group SYSTEM "avahi-service.dtd">
          <service-group>
            <name>${id}</name>
            <service>
              <type>_kdeconnect._udp</type>
              <port>${toString port}</port>
              <txt-record>id=${id}</txt-record>
              <txt-record>name=Test phone</txt-record>
              <txt-record>type=phone</txt-record>
              <txt-record>protocol=8</txt-record>
            </service>
          </service-group>
        '';
      };
      # The second port is where a file it sends is fetched.
      networking.firewall.allowedTCPPorts = [
        port
        1739
      ];
      # What it is told to do is written to /run/phone/do.
      systemd.services.phone = {
        wantedBy = [ "multi-user.target" ];
        path = [ pkgs.openssl ];
        serviceConfig = {
          RuntimeDirectory = "phone";
          # Its key, which the computer knows it by.
          RuntimeDirectoryPreserve = true;
          ExecStart = "${lib.getExe pkgs.python3} -u ${./phones/phone.py} ${id} ${toString port}";
        };
      };
    };

  nodes.desktop =
    { pkgs, ... }:
    {
      imports = [ ../modules/phones.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      # As in losos-boxes.nix: network.nix's mDNS, with networkd keeping the
      # test network's address.
      networking.useNetworkd = true;
      systemd.network.networks."40-eth1".networkConfig.MulticastDNS = true;
      services.resolved = {
        enable = true;
        settings.Resolve.MulticastDNS = true;
      };
      networking.firewall.allowedUDPPorts = [ 5353 ];

      # The session that the phone locks.
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };
      services.getty.autologinUser = "alice";

      environment.systemPackages = [
        # Asks the service what Settings' Phones page asks it.
        (pkgs.writers.writePython3Bin "ask" { } (builtins.readFile ./phones/ask.py))
        (pkgs.writeShellScriptBin "losos-schizo" "echo mode=off")
      ];
    };

  testScript = builtins.readFile ./phones/steps.py;
}
