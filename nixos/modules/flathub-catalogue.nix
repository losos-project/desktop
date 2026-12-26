# Remotes' catalogues, kept fresh: every app's name, icon and release notes,
# which the Store reads from /var/lib/flatpak/appstream (docs/store.md). The
# Store itself fetches it only when there is none at all. Each remote is its
# own unit, so a hub that does not answer does not hold the other, and
# Flathub's seed is not waiting on FlatPark.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # Until it gets through, so a computer first started offline has the
  # catalogue soon after it has a network. Not after the person disabled or
  # removed that remote: `remotes` lists what is enabled.
  #
  # It waits here and not with Restart=: systemd starts nothing in a slice
  # that focus mode has frozen (focus.nix), and a restart that came due then
  # was never made up for. This sleeps on and carries on after.
  fetch =
    remote:
    pkgs.writeShellApplication {
      name = "losos-${remote}-catalogue";
      runtimeInputs = [
        config.services.flatpak.package
        pkgs.coreutils
        pkgs.gnugrep
      ];
      text = ''
        wait=30
        while flatpak remotes --system --columns=name | grep -qx ${lib.escapeShellArg remote}; do
          # A network can take a connection and then say nothing.
          timeout 30m flatpak update --system --appstream --noninteractive ${lib.escapeShellArg remote} && exit 0
          sleep "$wait"
          wait=$((wait < 480 ? wait * 2 : 900))
        done
      '';
    };

  whose = {
    flathub = "Flathub's";
    flatpark = "FlatPark's";
  };

  forRemote = remote: {
    services."flatpak-${remote}-catalogue" = {
      description = "Fetch ${whose.${remote}} catalogue of apps";
      wants = [ "network-online.target" ];
      after = [
        "flatpak-${remote}.service"
        "network-online.target"
      ];
      serviceConfig = {
        # Started once it runs, so nothing waits for the download.
        Type = "exec";
        # Whatever becomes of it, the dash keeps it from being a failed unit.
        # systemd-boot-check-no-failures counts those (boot.nix), and this is no
        # reason to go back to the older image.
        ExecStart = "-${lib.getExe (fetch remote)}";

        # Root, whose /var/lib/flatpak is, with nothing else to write and one
        # capability: a download the Store could not finish stays in the repo as
        # the user `flatpak`'s, and ostree fails when it cannot clear it away. Of
        # /run, where systemd and libvirt would do whatever root asks, it has only
        # what looks up names.
        CapabilityBoundingSet = "CAP_DAC_OVERRIDE";
        NoNewPrivileges = true;
        ProtectSystem = "strict";
        ReadWritePaths = "/var/lib/flatpak";
        TemporaryFileSystem = "/run";
        BindReadOnlyPaths = [
          "-/run/nscd"
          "-/run/systemd/resolve"
        ];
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
        SystemCallArchitectures = "native";
        SystemCallFilter = [ "@system-service" ];
      };
    };

    # Shortly after a start, for the first one, and daily; a computer that was
    # off for the day's catches up.
    timers."flatpak-${remote}-catalogue" = {
      description = "Fetch ${whose.${remote}} catalogue of apps daily";
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnBootSec = "2min";
        OnCalendar = "daily";
        Persistent = true;
        # So the hubs do not see every computer at midnight.
        RandomizedDelaySec = "10min";
      };
    };
  };
in
{
  systemd = lib.mkMerge [
    (forRemote "flathub")
    (forRemote "flatpark")
  ];
}
