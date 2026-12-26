# The eID machine (eid-signin.nix), and the eID klient the host downloads for
# it: the image carries no part of it.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.eidSignin;
  name = "losos-eid";
  # losos-eid-fetch.service's StateDirectory under DynamicUser.
  share = "/var/lib/private/losos-eid";
  # The same folder where QEMU, which is not root, can reach it: systemd
  # lets nobody else through /var/lib/private.
  machineShare = "/run/losos-eid-klient";
in
{
  config = lib.mkIf (cfg.enable && cfg.machine) {
    losos.serviceMachines.${name} = {
      module = ../guest/eid-machine.nix;
      title = "The eID card's sign-in machine";
      cid = cfg.machineCid;
      extraDevices = ''
        <filesystem type='mount' accessmode='squash'>
          <source dir='${machineShare}'/>
          <target dir='losos-eid'/>
          <readonly/>
        </filesystem>
      '';
    };

    systemd.mounts = [
      {
        description = "The eID klient, for the eID machine";
        what = share;
        where = machineShare;
        type = "none";
        options = "bind,ro,nosuid,nodev";
      }
    ];
    systemd.services."losos-service-machine-${name}".unitConfig.RequiresMountsFor = machineShare;

    # The eID machine runs from the first boot that has the eID klient
    # downloaded, which is when someone turned eID sign-in on: at the
    # first login screen after it, the card is ready to be asked.
    systemd.paths.losos-eid-machine = {
      description = "Start the eID machine once the eID klient is here";
      wantedBy = [ "multi-user.target" ];
      pathConfig = {
        PathExists = "${share}/ready";
        Unit = "losos-service-machine-${name}.service";
      };
    };

    # Downloads the eID klient for the machine, when losos-eid-signin
    # starts it through losos-system (an administrator's to allow) and weekly after, for the Ministry's updates.
    # As nobody in particular: the download is unpacked, never run,
    # here.
    systemd.services.losos-eid-fetch = {
      description = "Download the eID klient for the eID machine";
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];
      serviceConfig = {
        Type = "oneshot";
        DynamicUser = true;
        StateDirectory = name;
        # -e: a download that failed is not marked as there, or the eID
        # machine would start without the klient and the card take the
        # blame.
        ExecStart = pkgs.writeShellScript "losos-eid-fetch-for-machine" ''
          set -e
          ${lib.getExe pkgs.losos-eid-fetch} "$STATE_DIRECTORY"
          touch "$STATE_DIRECTORY/ready"
        '';
        ProtectSystem = "strict";
        ProtectHome = true;
        PrivateTmp = true;
        PrivateDevices = true;
        RestrictAddressFamilies = [
          "AF_UNIX"
          "AF_INET"
          "AF_INET6"
        ];
        NoNewPrivileges = true;
        CapabilityBoundingSet = "";
      };
    };
    systemd.timers.losos-eid-fetch = {
      description = "Look for a new eID klient weekly";
      wantedBy = [ "timers.target" ];
      unitConfig.ConditionPathExists = "${share}/ready";
      timerConfig = {
        OnCalendar = "weekly";
        Persistent = true;
        RandomizedDelaySec = "6h";
      };
    };
  };
}
