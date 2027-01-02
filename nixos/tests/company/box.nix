# The company test's box (../company.nix): Authelia as LosOS Login behind nginx,
# and stand-ins for the routes of lososd's that the bridge asks.
{
  boxName,
  adaPassword,
  bobPassword,
  bobNewPassword,
  carolPassword,
  directoryToken,
}:

{ lib, pkgs, ... }:
let
  cert = import ../box-certificate.nix { inherit pkgs boxName; };
  people = import ./people.nix {
    inherit
      pkgs
      adaPassword
      bobPassword
      bobNewPassword
      carolPassword
      ;
  };
  # What lososd's `GET /api/edge` says on a box that goes through a gateway
  # of the secondary cluster `office`.
  edge = builtins.toJSON {
    path = {
      name = "office-1";
      url = "http://gateway.local:8443";
      tunnel = "gateway.local:7000";
      source = "lan";
      tier = "secondary";
      cluster = "office";
      member = "office-1";
    };
  };
  authz = ''
    internal;
    proxy_pass http://127.0.0.1:9091/auth/api/authz/auth-request;
    proxy_pass_request_body off;
    proxy_set_header Content-Length "";
    proxy_set_header X-Original-Method $request_method;
    proxy_set_header X-Original-URL https://$host$request_uri;
    proxy_set_header X-Forwarded-Proto https;
    proxy_set_header X-Forwarded-Host $host;
  '';
  # A location that opens `answer` for those who are signed in.
  signedIn = answer: {
    extraConfig = "auth_request /internal/authz;";
    tryFiles = "/nothing ${answer}";
  };
  json = text: ''
    default_type application/json;
    return 200 '${text}';
  '';
in
{
  environment.systemPackages = [ pkgs.curl ];
  # The box asks itself by its own name, as nothing here answers mDNS.
  networking.hosts."127.0.0.1" = [ boxName ];
  networking.firewall.allowedTCPPorts = [
    80
    443
  ];
  services.authelia.instances.losos = {
    enable = true;
    secrets = {
      storageEncryptionKeyFile = "/etc/authelia/storage";
      jwtSecretFile = "/etc/authelia/jwt";
      sessionSecretFile = "/etc/authelia/session";
    };
    # As modules/identity.nix in the LosOS repository has it, where it
    # matters here: under /auth, the file backend read on every request,
    # everyone with an account let through at one factor.
    settings = {
      server.address = "tcp://127.0.0.1:9091/auth";
      ntp.disable_startup_check = true;
      authentication_backend = {
        password_reset.disable = true;
        password_change.disable = true;
        refresh_interval = "always";
        file = {
          path = "/var/lib/losos-identity/users.yml";
          watch = true;
        };
      };
      access_control = {
        default_policy = "deny";
        rules = [
          {
            domain = boxName;
            policy = "one_factor";
          }
        ];
      };
      # A test of wrong passwords must not get its people banned.
      regulation.max_retries = 0;
      session.cookies = [
        {
          domain = boxName;
          authelia_url = "https://${boxName}/auth/";
        }
      ];
      storage.local.path = "/var/lib/authelia-losos/db.sqlite3";
      notifier.filesystem.filename = "/var/lib/authelia-losos/notifications.txt";
    };
  };
  environment.etc =
    lib.genAttrs [ "authelia/storage" "authelia/jwt" "authelia/session" ] (_: {
      mode = "0400";
      user = "authelia-losos";
      text = "a-test-secret-of-more-than-twenty-characters";
    })
    // {
      # Each version of the people file, for the test to put in place.
      "people".source = people.files;
    };
  systemd.tmpfiles.settings."10-people" = {
    "/var/lib/losos-identity".d.mode = "0755";
    "/var/lib/losos-identity/users.yml".C = {
      argument = "${people.files}/joined.yml";
      mode = "0644";
    };
  };
  systemd.services.fake-mesh-ci = {
    wantedBy = [ "multi-user.target" ];
    serviceConfig = {
      ExecStart = import ./fake-ci.nix { inherit pkgs directoryToken; };
      StateDirectory = "fake-ci";
    };
  };
  services.nginx = {
    enable = true;
    virtualHosts.${boxName} = {
      default = true;
      addSSL = true;
      sslCertificate = "${cert}/box.crt";
      sslCertificateKey = "${cert}/box.key";
      locations."/setup/".alias = "${cert}/setup/";
      locations."/auth/" = {
        proxyPass = "http://127.0.0.1:9091";
        extraConfig = ''
          proxy_set_header Host $host;
          proxy_set_header X-Forwarded-Proto https;
          proxy_set_header X-Forwarded-Host $host;
          proxy_set_header X-Forwarded-For $remote_addr;
        '';
      };
      locations."= /internal/authz".extraConfig = authz;
      # `return` answers before `auth_request` has asked, so each answer is
      # in a location of its own, which try_files opens afterwards.
      locations."= /api/edge" = signedIn "@edge";
      locations."@edge".extraConfig = json edge;
      locations."= /api/devices/directory" = signedIn "@joined";
      locations."@joined".extraConfig =
        json ''{"token":"${directoryToken}","computer":{"id":"0123abcd","device":"desktop"}}'';
      locations."/api/directory/jobs/".proxyPass = "http://127.0.0.1:8099";
      locations."= /api/directory/people".extraConfig = ''
        if ($http_authorization != "Bearer ${directoryToken}") {
          return 401;
        }
        ${json people.directory}
      '';
    };
  };
}
