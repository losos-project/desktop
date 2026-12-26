# System-wide ad and tracker blocking from EasyList-style filter lists
# (nixos/pkgs/losos-adblock.nix, docs/adblock.md).
#
# Two halves from the same lists. Every program's DNS goes through
# losos-adblock's forwarder, which answers 0.0.0.0 (or ::) for a blocked
# domain and passes everything else on: resolved sends every query to it,
# because NetworkManager hands resolved a dummy link with the forwarder as
# its server for every domain, ahead of every network's own. That covers
# every app, Flatpaks and the Android layer included,
# but only whole domains. The rules that need a URL or a page (a path, a
# hidden element) are compiled into WebKit content blockers, which Danube
# loads into every page.
#
# The forwarder is also where DNS leaves the machine, so it is where it is
# encrypted: with encrypted DNS on, as it is unless someone turns it off,
# it asks the servers in `encryptedDns.servers` over HTTPS or TLS instead
# of the network's in plain DNS, and fails a query rather than fall back
# (docs/adblock.md). adblock-forwarder.nix runs it; the lists are here.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.adblock;
  hardening = import ./adblock-hardening.nix;
in
{
  imports = [
    ./adblock-options.nix
    ./adblock-forwarder.nix
  ];

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ pkgs.losos-adblock ];

    environment.etc."losos-adblock/lists".text = lib.concatLines cfg.lists;
    environment.etc."losos-adblock/allow".text = lib.concatLines cfg.allow;
    environment.etc."losos-adblock/encrypted-dns".text = lib.concatLines cfg.encryptedDns.servers;
    environment.etc."losos-adblock/encrypted-dns-default".text = "${cfg.encryptedDns.mode}\n";

    # Its own user, static rather than DynamicUser, so the state directory
    # it owns can stay readable by everyone: Danube reads the compiled
    # WebKit rule sets from it.
    users.users.losos-adblock = {
      isSystemUser = true;
      group = "losos-adblock";
    };
    users.groups.losos-adblock = { };

    systemd.services.losos-adblock-update = {
      description = "Fetch and compile losos-adblock's filter lists";
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];
      serviceConfig = hardening // {
        Type = "oneshot";
        ExecStart = "${lib.getExe pkgs.losos-adblock} update";
        # 2 means a list could not be fetched; the rest were compiled and
        # the last good copy of that one kept, so it is not a failure.
        SuccessExitStatus = [ 2 ];
        StateDirectory = "losos-adblock";
        StateDirectoryMode = "0755";
        UMask = "0022";
      };
    };

    # `losos-adblock encrypted-dns on|strict|off`, which Settings runs
    # by having losos-system start losos-adblock-encrypted-dns@on.service and
    # its siblings. The person at the screen may start those without a
    # password (system-control.nix). As the forwarder's own user, the one
    # that owns the switch in its state directory; the forwarder sees it
    # within a second.
    systemd.services."losos-adblock-encrypted-dns@" = {
      description = "Turn encrypted DNS %i";
      serviceConfig = hardening // {
        Type = "oneshot";
        ExecStart = "${lib.getExe pkgs.losos-adblock} encrypted-dns %i";
        StateDirectory = "losos-adblock";
        StateDirectoryMode = "0755";
        UMask = "0022";
        # It changes one file and talks to nobody.
        RestrictAddressFamilies = [ "AF_UNIX" ];
        PrivateNetwork = true;
      };
    };

    # Shortly after boot, so a fresh install blocks within minutes, and
    # daily after; a boot that missed a day catches up.
    systemd.timers.losos-adblock-update = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnBootSec = "2min";
        OnCalendar = "daily";
        Persistent = true;
        # Spread the daily fetch, so the list hosts do not see every
        # machine at midnight.
        RandomizedDelaySec = "5min";
      };
    };

    # The state directory exists from the first boot, before the first
    # update, for the forwarder and Danube to read.
    systemd.tmpfiles.rules = [ "d /var/lib/losos-adblock 0755 losos-adblock losos-adblock -" ];
  };
}
