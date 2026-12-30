# The PC's own drives in the files machine (files-machine.nix,
# docs/files-machine.md): internal disks, and SD cards in a reader that the
# PC keeps, having no IOMMU to hand it over with. The host's kernel mounts
# none of them. Their partitions are handed to sys-files, which reads them as
# it reads a stick.
#
#  - An internal drive is offered in Files and opened when somebody asks:
#    `losos-files open` has losos-files-drive@<device> started through
#    losos-system, so an administrator authenticates, as for udisks.
#  - A card is what somebody just put in, so it opens by itself, as a stick.
#
# The unit runs for as long as the machine has the drive, and holds it open
# for itself alone, so nothing on the host can mount it as well. What the
# machine wrote is on the drive before the unit has stopped.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  machine = "losos-service-machine-sys-files.service";
  files = lib.getExe pkgs.losos-files;

  drive = what: {
    description = "${what} %i in the files machine";
    bindsTo = [ machine ];
    after = [
      machine
      "losos-vm-call-relay.service"
    ];
    path = [
      pkgs.losos-vm-call
      pkgs.util-linux
    ];
    serviceConfig = {
      Type = "notify";
      ExecStart = "${files} hold %i";
      # However it ended, and also when it could not be opened.
      ExecStopPost = "${files} release %i";
      RuntimeDirectory = "losos-files-drives";
      # Why one could not be opened is read after its unit has failed.
      RuntimeDirectoryPreserve = true;
      # The machine may have to start first, under emulation too.
      TimeoutStartSec = "15min";
      TimeoutStopSec = "2min";

      ProtectSystem = "strict";
      ProtectHome = true;
      PrivateTmp = true;
      PrivateNetwork = true;
      NoNewPrivileges = true;
      ProtectKernelTunables = true;
      ProtectKernelModules = true;
      ProtectKernelLogs = true;
      ProtectControlGroups = true;
      RestrictAddressFamilies = [ "AF_UNIX" ];
      RestrictNamespaces = true;
      RestrictRealtime = true;
      SystemCallArchitectures = "native";
      LockPersonality = true;
      MemoryDenyWriteExecute = true;
    };
  };
in
{
  config = lib.mkIf config.losos.machines.files.enable {
    environment.systemPackages = [ pkgs.losos-files ];

    # Files is a Flatpak, and a sandbox never sees a folder that was made
    # after it started: neither the drives in it nor which ones are open.
    systemd.tmpfiles.settings."10-losos-files" = {
      "/run/media".d.mode = "0755";
      "/run/losos-files-drives".d.mode = "0755";
    };

    systemd.services."losos-files-drive@" = drive "Drive";
    systemd.services."losos-files-card@" = drive "Card";

    # After udev has found out what is on the card. The PC's own storage is
    # eMMC (type MMC) if it is anything here, and starts nothing.
    services.udev.extraRules = ''
      ACTION!="remove", SUBSYSTEM=="block", KERNEL=="mmcblk*", SUBSYSTEMS=="mmc", ATTRS{type}=="SD", ENV{ID_FS_USAGE}=="filesystem", ENV{UDISKS_SYSTEM}!="1", TAG+="systemd", ENV{SYSTEMD_WANTS}+="losos-files-card@%k.service"
    '';
  };
}
