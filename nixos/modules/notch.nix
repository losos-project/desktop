# Finds out whether this laptop's display has a notch (docs/notch.md), for
# derisk's top bar. Displays do not report one, so losos-notch searches for
# pictures of the laptop's model and measures them, once.
#
# The search is this computer's own SearXNG, which runs only while the unit
# does and listens on a socket in the unit's folder. The engines learn the
# model's name and the computer's address. The preview pictures come from
# the engines too, so no other website learns anything.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.notch;

  settings = (pkgs.formats.yaml { }).generate "searxng-notch.yml" {
    # The two whose previews are large enough to measure. `brave` is not
    # asked: the picture engine uses its connection.
    use_default_settings.engines.keep_only = [
      "bing images"
      "brave"
      "brave.images"
    ];
    # One of them downloads a list from a website of its own at the start.
    plugins = { };
    general.enable_metrics = false;
    search.formats = [ "json" ];
    server = {
      image_proxy = false;
      limiter = false;
    };
    outgoing.request_timeout = 10.0;
  };
in
{
  options.losos.notch.lookup = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Search for pictures of this laptop's model once, to learn whether its
      display has a notch. Without it, a notch's width is set by hand in
      Settings, Top bar.
    '';
  };

  config = lib.mkIf cfg.lookup {
    # derisk reads the width there while Settings leaves it automatic.
    environment.sessionVariables.DERISK_NOTCH = "/var/lib/losos-notch/width";

    users.users.losos-notch = {
      isSystemUser = true;
      group = "losos-notch";
    };
    users.groups.losos-notch = { };

    systemd.services.losos-notch = {
      description = "Find out whether the display has a notch";
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];
      # Search engines refuse Tor, and schizo mode tells nobody the model.
      unitConfig.ConditionPathExists = "!/var/lib/losos/schizo";
      # hostnamectl, and the search.
      path = [
        config.systemd.package
        pkgs.searxng
      ];
      environment = {
        SEARXNG_SETTINGS_PATH = settings;
        SSL_CERT_FILE = "/etc/ssl/certs/ca-certificates.crt";
      };
      serviceConfig = {
        Type = "oneshot";
        # Waits while focus mode is on (focus.nix).
        Slice = "losos-background.slice";
        # Without an answer it is tried again the next day, and is no reason
        # to go back to the older image (boot.nix counts failed units).
        ExecStart = "-${lib.getExe pkgs.losos-notch}";
        TimeoutStartSec = "10min";

        User = "losos-notch";
        StateDirectory = "losos-notch";
        RuntimeDirectory = "losos-notch";
        RuntimeDirectoryMode = "0700";

        # It decodes pictures from the network: nothing of the system or
        # the person's is in its reach.
        CapabilityBoundingSet = "";
        NoNewPrivileges = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        ProtectProc = "invisible";
        ProtectClock = true;
        ProtectHostname = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        ProtectControlGroups = true;
        PrivateDevices = true;
        PrivateTmp = true;
        PrivateUsers = true;
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_UNIX"
        ];
        RestrictNamespaces = true;
        RestrictRealtime = true;
        LockPersonality = true;
        MemoryMax = "1G";
        SystemCallArchitectures = "native";
        SystemCallFilter = [ "@system-service" ];
        UMask = "0022";
      };
    };

    # Not while the computer starts. The program ends at once when it knows
    # this laptop.
    systemd.timers.losos-notch = {
      description = "Find out whether the display has a notch";
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnBootSec = "2min";
        OnUnitInactiveSec = "1d";
      };
    };
  };
}
