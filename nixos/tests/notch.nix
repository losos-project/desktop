# The search for a laptop's notch (notch.nix, docs/notch.md): SearXNG in the
# unit's sandbox asks Bing, which is this machine's own web server here, and
# the pictures it answers with are measured. The model's name is asked for
# once, and not at all on a desktop computer or in schizo mode.
{ lib, pkgs, ... }:

let
  # An authority and its certificate for the two addresses: ureq does not
  # take one that is its own authority.
  certificate = pkgs.runCommand "bing-certificate" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir $out
    new="openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 36500"
    $new -keyout ca-key.pem -out $out/ca.pem -subj /CN=authority
    $new -CA $out/ca.pem -CAkey ca-key.pem -keyout $out/key.pem -out $out/cert.pem \
      -subj /CN=www.bing.com -addext basicConstraints=critical,CA:FALSE \
      -addext 'subjectAltName=DNS:www.bing.com,DNS:ts1.mm.bing.net'
    chmod 644 $out/key.pem
  '';

  hit =
    picture: title:
    let
      about = builtins.toJSON {
        purl = "https://shop.test/${picture}";
        murl = "https://shop.test/${picture}.jpg";
        turl = "https://ts1.mm.bing.net/${picture}.jpg";
        desc = "";
      };
    in
    ''
      <li><a class="iusc" m="${lib.escapeXML about}"></a>
      <div class="infnmpt"><a href="#">${title}</a></div></li>
    '';

  # Five laptops with a notch 56 of 476 pixels wide, each with a wallpaper
  # of its own, and a picture of another model, which is not fetched.
  web =
    pkgs.runCommand "bing"
      {
        nativeBuildInputs = [ pkgs.imagemagick ];
        page = ''
          <html><body><ul class="dgControl_list">
          ${lib.concatMapStrings (colour: hit colour "Notched NB-7 in ${colour}") [
            "orange"
            "skyblue"
            "pink"
            "gold"
            "white"
          ]}
          ${hit "other" "Notched NB-8"}
          </ul></body></html>
        '';
        passAsFile = [ "page" ];
      }
      ''
        mkdir -p $out/images
        cp $pagePath $out/images/async
        for colour in orange skyblue pink gold white; do
          magick -size 520x330 xc:gray -fill black -draw 'rectangle 14,20 505,319' \
            -fill $colour -draw 'rectangle 22,28 497,311' \
            -fill black -draw 'rectangle 232,28 287,38' $out/$colour.jpg
        done
      '';
in
{
  name = "losos-desktop-notch";

  node.pkgsReadOnly = false;

  nodes.machine = {
    imports = [ ../modules/notch.nix ];
    nixpkgs.overlays = [ (import ../pkgs) ];

    # Started by the test.
    systemd.timers.losos-notch.enable = false;
    # What the test says the computer is. NixOS has hostnamed read the one
    # in its own /etc/static.
    systemd.services.systemd-hostnamed.environment.SYSTEMD_ETC_MACHINE_INFO =
      lib.mkForce "/etc/machine-info";

    networking.hosts."127.0.0.1" = [
      "www.bing.com"
      "ts1.mm.bing.net"
    ];
    # Writes down every other name that is looked up, and knows none.
    services.dnsmasq = {
      enable = true;
      settings = {
        log-queries = true;
        no-resolv = true;
      };
    };
    services.timesyncd.enable = false;
    security.pki.certificateFiles = [ "${certificate}/ca.pem" ];
    services.nginx = {
      enable = true;
      virtualHosts."www.bing.com" = {
        serverAliases = [ "ts1.mm.bing.net" ];
        onlySSL = true;
        sslCertificate = "${certificate}/cert.pem";
        sslCertificateKey = "${certificate}/key.pem";
        root = web;
        locations."= /images/async".extraConfig = "default_type text/html;";
      };
    };
  };

  testScript = ''
    asked = "grep -c 'GET /images/async' /var/log/nginx/access.log"

    def be(chassis):
        """What hostnamed says the computer is."""
        machine.succeed(
            f"printf 'CHASSIS={chassis}\nHARDWARE_VENDOR=Notched\nHARDWARE_MODEL=NB-7\n' > /etc/machine-info",
            "systemctl restart systemd-hostnamed.service",
        )

    machine.wait_for_unit("nginx.service")
    be("laptop")

    with subtest("schizo mode asks nobody"):
        machine.succeed("mkdir -p /var/lib/losos && touch /var/lib/losos/schizo")
        machine.succeed("systemctl start losos-notch.service")
        machine.fail(asked)
        machine.succeed("rm /var/lib/losos/schizo")

    with subtest("a laptop's notch is found"):
        machine.succeed("systemctl start losos-notch.service")
        print(machine.succeed("journalctl -u losos-notch.service --no-pager"))
        machine.succeed("journalctl -u losos-notch.service | grep '5 of 5 pictures show a notch'")
        width = int(machine.succeed("runuser -u nobody -- cat /var/lib/losos-notch/width"))
        assert abs(width - 118) <= 4, width

    with subtest("only the engines learn anything, and that is the model's name"):
        search = machine.succeed("grep 'GET /images/async' /var/log/nginx/access.log")
        assert "q=Notched+NB-7+front&" in search, search
        names = machine.succeed(
            "journalctl -u dnsmasq.service -o cat | sed -n 's/^query.* \\(.*\\) from .*/\\1/p' | sort -u"
        )
        assert names.split() == ["search.brave.com"], names

    with subtest("it is searched for once"):
        machine.succeed("systemctl start losos-notch.service")
        machine.succeed("journalctl -u losos-notch.service | grep 'was looked up before'")
        assert machine.succeed(asked).strip() == "1"

    with subtest("a desktop computer is not searched for"):
        machine.succeed("rm /var/lib/losos-notch/*")
        be("desktop")
        machine.succeed("systemctl start losos-notch.service")
        machine.succeed("journalctl -u losos-notch.service | grep 'This is not a laptop.'")
        machine.succeed("test ! -e /var/lib/losos-notch/width")
        assert machine.succeed(asked).strip() == "1"
  '';
}
