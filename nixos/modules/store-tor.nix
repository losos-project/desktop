# The Store through Tor (docs/store.md, "Through Tor"): a choice for the
# whole computer, off unless someone makes it. While it is on, a Tor client
# on this computer carries what losos-catalogues asks and downloads, and
# losos-catalogues reaches nothing any other way (src/route.rs). Flathub is
# not part of it: flatpak downloads that itself.
{ lib, pkgs, ... }:

let
  flag = "/var/lib/losos/store-tor";

  torrc = pkgs.writeText "store-torrc" ''
    # losos-catalogues connects here; nothing outside this computer can.
    # A circuit for each server: one exit does not see them all.
    SocksPort 127.0.0.1:9052 IsolateDestAddr
    ClientOnly 1
    DataDirectory /var/lib/losos-store-tor
    AvoidDiskWrites 1
    Log notice stderr
  '';
in
{
  systemd.services.losos-store-tor = {
    description = "Tor for the Store";
    wants = [ "network-online.target" ];
    after = [ "network-online.target" ];
    wantedBy = [ "multi-user.target" ];
    unitConfig.ConditionPathExists = flag;
    serviceConfig = {
      Type = "exec";
      ExecStart = "${lib.getExe pkgs.tor} -f ${torrc}";
      Restart = "on-failure";
      RestartSec = 5;
      DynamicUser = true;
      StateDirectory = "losos-store-tor";
      StateDirectoryMode = "0700";
      UMask = "0077";
      CapabilityBoundingSet = "";
      NoNewPrivileges = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      PrivateTmp = true;
      PrivateDevices = true;
      ProtectClock = true;
      ProtectHostname = true;
      ProtectKernelLogs = true;
      ProtectKernelTunables = true;
      ProtectKernelModules = true;
      ProtectControlGroups = true;
      RestrictAddressFamilies = [
        "AF_INET"
        "AF_INET6"
        "AF_UNIX"
      ];
      RestrictNamespaces = true;
      RestrictRealtime = true;
      LockPersonality = true;
      SystemCallArchitectures = "native";
      SystemCallFilter = [ "@system-service" ];
    };
  };

  # What the Store's switch has losos-system start. The person at the screen
  # may, without a password, as with Settings' Network switches
  # (system-control.nix).
  systemd.services."losos-store-tor@" = {
    description = "Turn Tor for the Store %i";
    path = [
      pkgs.coreutils
      pkgs.systemd
    ];
    serviceConfig.Type = "oneshot";
    scriptArgs = "%i";
    script = ''
      case $1 in
        on)
          mkdir -p "$(dirname ${flag})"
          touch ${flag}
          systemctl start losos-store-tor.service
          ;;
        off)
          rm -f ${flag}
          systemctl stop losos-store-tor.service
          ;;
        *)
          echo "losos-store-tor: '$1' is neither on nor off" >&2
          exit 2
          ;;
      esac
    '';
  };

  security.polkit.extraConfig = ''
    polkit.addRule(function (action, subject) {
      var own = ["losos-store-tor@on.service", "losos-store-tor@off.service"];
      if (
        action.id === "org.losos1.system.manage-units" &&
        subject.local &&
        subject.active &&
        action.lookup("verb") === "start" &&
        own.indexOf(action.lookup("unit")) >= 0
      ) {
        return polkit.Result.YES;
      }
      return polkit.Result.NOT_HANDLED;
    });
  '';
}
