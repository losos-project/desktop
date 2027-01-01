# What the ad blocker blocks, and whom it asks for the rest (adblock.nix).
{ lib, ... }:

{
  options.losos.adblock = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Block ads and trackers for every app, from `lists`.";
    };

    lists = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [
        "https://easylist.to/easylist/easylist.txt"
        "https://easylist.to/easylist/easyprivacy.txt"
        "https://adguardteam.github.io/AdGuardSDNSFilter/Filters/filter.txt"
        "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=hosts&showintro=0&mimetype=plaintext"
      ];
      description = ''
        Filter lists, by https URL or absolute path: Adblock Plus syntax
        (EasyList, EasyPrivacy, AdGuard's), hosts files, or one domain per
        line. URLs are fetched daily. An administrator adds more with
        `losos-adblock list add` (adblock-own.nix).
      '';
    };

    encryptedDns = {
      mode = lib.mkOption {
        type = lib.types.enum [
          "on"
          "strict"
          "off"
        ];
        default = "on";
        description = ''
          Encrypted DNS until someone chooses otherwise, in Settings (on
          or off) or with `losos-system start
          losos-adblock-encrypted-dns@<mode>`, which
          /var/lib/losos-adblock/encrypted-dns records. `on` asks
          the network's server while a captive portal is in the way, as
          Android's Private DNS does; `strict` never does.
        '';
      };

      servers = lib.mkOption {
        type = lib.types.listOf lib.types.str;
        # Two operators, so one being down or blocked is not the end of
        # name resolution, both non-profit or no-logging and outside the
        # five-eyes jurisdictions: Quad9 (Switzerland) and Mullvad
        # (Sweden). Neither filters here: the blocking is this machine's
        # own. Over HTTPS first, which on 443 looks like any web page, and
        # over TLS after, for a network that breaks the other; one that
        # blocks 853 costs a single timeout before it rests (encrypted.rs).
        default = [
          "https://dns.quad9.net/dns-query 9.9.9.9 149.112.112.112 2620:fe::fe 2620:fe::9"
          "https://dns.mullvad.net/dns-query 194.242.2.2 2a07:e340::2"
          "tls://dns.quad9.net 9.9.9.9 149.112.112.112 2620:fe::fe 2620:fe::9"
          "tls://dns.mullvad.net 194.242.2.2 2a07:e340::2"
        ];
        description = ''
          The servers the forwarder asks while encrypted DNS is on, in
          order, each as its URL, `https://` for DNS over HTTPS or
          `tls://` for DNS over TLS, followed by the addresses to reach it
          at: the addresses are never looked up, since that lookup would
          be a plain query of its own. Those that `losos-adblock server
          add` adds replace these.
        '';
      };
    };

    allow = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      example = [ "example.com" ];
      description = ''
        Domains never blocked, with their subdomains, whatever the lists
        say; in the browser, nothing is blocked on their pages either.
        `losos-adblock allow add` adds more.
      '';
    };
  };
}
