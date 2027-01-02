# Notices when newer releases are kept from this machine (docs/releases.md,
# "Knowing that a release is the newest").
#
# A release's signatures say that it is LosOS's, and not that it is the newest.
# Whoever can answer for the documentation site, or only block it, could leave
# a machine on an old version for good: sysupdate would find nothing newer and
# call that a success. So the site also carries, for each channel, which
# version is the newest and when that was signed, with the release key and anew
# every day (tools/sign-newest.ts).
#
# losos-update-confirmed reads it a few times a day. It keeps when the machine was
# last known to have the newest version, by the time in the signed file, and
# once that is losos.update.confirmedWithin days ago its status says so, which
# is an icon in the top bar (indicators.nix). It also says when the system that
# runs is older than one that has run here before. It changes nothing: a PC
# without a network for a month is told the truth and goes on working.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.update;
  source = config.services.losos-update-source;
  watch = import ./update-confirmed-watch.nix { inherit lib pkgs; } {
    inherit (source) followed index releaseSigned;
    inherit (config.losos) version;
    inherit (config.system.image) id;
    days = cfg.confirmedWithin;
    labels = "${pkgs.util-linux}/bin/lsblk --noheadings --raw --output PARTLABEL";
  };
in
{
  imports = [ ./indicators.nix ];

  options.losos.update.confirmedWithin = lib.mkOption {
    type = lib.types.ints.positive;
    default = 7;
    description = ''
      For how many days a machine may not hear, signed, that it has its
      channel's newest version before it says so in the top bar.
    '';
  };

  config =
    lib.mkIf (config.systemd.sysupdate.enable && source.index != null && source.releaseSigned != null)
      {
        systemd.services.losos-update-confirmed = {
          description = "Check that this is the newest system";
          # Ordered as losos-limine-bless is, which also has to wait for the
          # end of the start (limine-tries.nix).
          wantedBy = [ "basic.target" ];
          after = [
            "local-fs.target"
            "network.target"
            "boot-complete.target"
          ];
          conflicts = [ "shutdown.target" ];
          before = [ "shutdown.target" ];
          unitConfig.DefaultDependencies = false;
          serviceConfig = {
            ExecStart = lib.getExe watch;
            # systemd-notify is a program of its own.
            NotifyAccess = "all";
            Restart = "on-failure";
            RestartSec = "15min";
            StateDirectory = "losos-update-confirmed";
            RuntimeDirectory = "losos-update-confirmed";
            DynamicUser = true;
            ProtectSystem = "strict";
            ProtectHome = true;
            ProtectKernelTunables = true;
            ProtectControlGroups = true;
            NoNewPrivileges = true;
            RestrictAddressFamilies = [
              "AF_INET"
              "AF_INET6"
              "AF_UNIX"
            ];
            CapabilityBoundingSet = "";
            SystemCallFilter = [ "@system-service" ];
          };
        };

        losos.indicators.update-confirmed = {
          units = [ "losos-update-confirmed.service" ];
          states = [
            {
              status = "Older";
              label = "The system went back to an older version";
              svg = ./indicators/update-older.svg;
            }
            {
              status = "Not confirmed";
              label = "Can't confirm that the system is up to date";
              svg = ./indicators/update-not-confirmed.svg;
            }
          ];
          opens = {
            app = "org.derisk.settings";
            action = "system";
          };
        };
      };
}
