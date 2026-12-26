# The backup test's box (../backup.nix): Nextcloud and Forgejo behind the front
# nginx, as a LosOS box serves them.
{ boxName }:

{ pkgs, ... }:
let
  cert = import ../box-certificate.nix { inherit pkgs boxName; };
in
{
  virtualisation.memorySize = 2048;
  environment.systemPackages = [ pkgs.curl ];
  networking.firewall.allowedTCPPorts = [
    80
    443
  ];
  services.nextcloud = {
    enable = true;
    package = pkgs.nextcloud33;
    # Its own vhost on loopback; the front one below carries it at
    # /nextcloud as the box does.
    hostName = "nextcloud.internal";
    config = {
      dbtype = "sqlite";
    };
    settings = {
      trusted_domains = [ boxName ];
      trusted_proxies = [ "127.0.0.1" ];
      overwritehost = boxName;
      overwriteprotocol = "https";
      overwritewebroot = "/nextcloud";
    };
  };
  services.forgejo = {
    enable = true;
    # As a box has it, for the repository whose LFS objects go up.
    lfs.enable = true;
    settings.server = {
      ROOT_URL = "https://${boxName}/git/";
      HTTP_ADDR = "127.0.0.1";
      HTTP_PORT = 3000;
    };
  };
  services.nginx = {
    enable = true;
    virtualHosts."nextcloud.internal".listen = [
      {
        addr = "127.0.0.1";
        port = 8080;
      }
    ];
    virtualHosts.${boxName} = {
      default = true;
      addSSL = true;
      sslCertificate = "${cert}/box.crt";
      sslCertificateKey = "${cert}/box.key";
      locations."/setup/".alias = "${cert}/setup/";
      locations."/nextcloud/" = {
        proxyPass = "http://127.0.0.1:8080/";
        extraConfig = ''
          client_max_body_size 512M;
          proxy_request_buffering off;
        '';
      };
      locations."/git/" = {
        proxyPass = "http://127.0.0.1:3000/";
        extraConfig = "client_max_body_size 512M;";
      };
    };
  };
}
