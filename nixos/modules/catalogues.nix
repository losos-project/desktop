# The apps for the Android, Windows and macOS guests, for the Store
# (docs/store.md, "Apps for other systems"): F-Droid's, IzzyOnDroid's,
# winget's and Homebrew's lists, fetched once a day into
# /var/lib/losos-catalogues, which everyone may read.
{ lib, pkgs, ... }:

{
  imports = [ ./store-tor.nix ];

  environment.systemPackages = [ pkgs.losos-catalogues ];

  # Static rather than DynamicUser, so the lists stay readable by everyone.
  users.users.losos-catalogues = {
    isSystemUser = true;
    group = "losos-catalogues";
  };
  users.groups.losos-catalogues = { };

  systemd.services.losos-catalogues = {
    description = "Fetch the lists of Android, Windows and macOS apps";
    wants = [ "network-online.target" ];
    after = [
      "network-online.target"
      "losos-store-tor.service"
    ];
    serviceConfig = {
      # Started once it runs, so nothing waits for the download.
      Type = "exec";
      # The dash keeps a list that did not come from being a failed unit,
      # which systemd-boot-check-no-failures counts (boot.nix). The last
      # good copy of that list stays.
      ExecStart = "-${lib.getExe pkgs.losos-catalogues} fetch";
      User = "losos-catalogues";
      Group = "losos-catalogues";
      # Waits while focus mode is on (focus.nix).
      Slice = "losos-background.slice";
      StateDirectory = "losos-catalogues";
      StateDirectoryMode = "0755";
      UMask = "0022";
      Nice = 10;
      # Everything here is what someone else sent.
      CapabilityBoundingSet = "";
      NoNewPrivileges = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      PrivateTmp = true;
      PrivateDevices = true;
      ProtectKernelTunables = true;
      ProtectKernelModules = true;
      ProtectControlGroups = true;
      RestrictAddressFamilies = [
        "AF_INET"
        "AF_INET6"
        "AF_UNIX"
      ];
      RestrictNamespaces = true;
      LockPersonality = true;
      MemoryDenyWriteExecute = true;
      SystemCallArchitectures = "native";
      SystemCallFilter = [ "@system-service" ];
    };
  };

  # As Flathub's catalogue (flathub-catalogue.nix): soon after a start, and
  # daily, not at the same minute on every computer.
  systemd.timers.losos-catalogues = {
    description = "Fetch the lists of Android, Windows and macOS apps daily";
    wantedBy = [ "timers.target" ];
    timerConfig = {
      OnBootSec = "3min";
      OnCalendar = "daily";
      Persistent = true;
      RandomizedDelaySec = "10min";
    };
  };
}
