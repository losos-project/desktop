# The unit that runs a machine someone made, losos-machine@NAME.service, and
# its TPM's (machine-keeper.nix; src/losos-machine-keeper/src/unit.rs).
#
#  - QEMU is an account that is there only while the machine runs, with no
#    capabilities. It sees no home, and may open none of the machine's disks,
#    keys or devices: what root opened for it comes with it, through systemd's
#    store of open files.
#  - Of the devices it can open, each start says which: DeviceAllow is the
#    machine's own (`allow`, src/losos-machine-keeper/src/unit/host.rs).
#  - Its network cards are taps that only its account can open, on a bridge
#    whose filter was told of them first (machine-labels.nix).
#  - Its monitor is a socket in a folder that only its account and root reach.
#    Its screen is in another, where the keeper lets whoever may see it.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  keeper = lib.getExe pkgs.losos-machine-keeper;
  labels = config.systemd.services ? losos-machine-labels;
  confined = {
    CapabilityBoundingSet = "";
    NoNewPrivileges = true;
    ProtectSystem = "strict";
    ProtectHome = true;
    PrivateTmp = true;
    PrivateIPC = true;
    ProtectProc = "invisible";
    ProtectClock = true;
    ProtectControlGroups = true;
    ProtectHostname = true;
    ProtectKernelLogs = true;
    ProtectKernelModules = true;
    ProtectKernelTunables = true;
    LockPersonality = true;
    RestrictNamespaces = true;
    RestrictRealtime = true;
    RestrictSUIDSGID = true;
    SystemCallArchitectures = "native";
    SystemCallFilter = [ "@system-service" ];
    # A crash dump would hold what the machine had in memory or on its screen.
    LimitCORE = 0;
  };
in
{
  systemd.services."losos-machine@" = {
    description = "The machine %I";
    # Turned off before these, whatever else ends with the computer.
    after = [
      "losos-machine-tpm@%i.service"
      "losos-bridge-virbr0.service"
      "losos-machine-labels.service"
      "systemd-tmpfiles-setup.service"
      "dbus.socket"
    ];
    path = [
      config.systemd.package
      pkgs.coreutils
      pkgs.iproute2
      pkgs.kmod
    ];
    environment = {
      LOSOS_QEMU = "${pkgs.qemu_kvm}";
    }
    // lib.optionalAttrs labels {
      LOSOS_MACHINE_LABELS = lib.getExe pkgs.losos-machine-labels;
    };
    serviceConfig = confined // {
      Type = "exec";
      Slice = "machine.slice";
      # The `+` parts are root's.
      ExecStartPre = "+${keeper} prepare %i";
      ExecStart = "${keeper} run %i";
      ExecStartPost = "+${keeper} ready %i";
      # Asked to shut down, then ended if it has not within two minutes.
      ExecStop = "+${keeper} stop %i";
      ExecStopPost = "+${keeper} ended %i";
      TimeoutStopSec = 150;
      # The files root opened, until QEMU has them.
      NotifyAccess = "all";
      FileDescriptorStoreMax = 128;

      DynamicUser = true;
      SupplementaryGroups = [
        "kvm"
        "render"
      ];
      RuntimeDirectory = "losos-vm/%i";
      RuntimeDirectoryMode = "0700";
      DevicePolicy = "closed";
      # libusb listens for devices, though it is handed each one it uses.
      RestrictAddressFamilies = [
        "AF_UNIX"
        "AF_NETLINK"
      ];
      # A device of the computer's reaches all of the machine's memory, which
      # stays in place for it.
      LimitMEMLOCK = "infinity";
      UMask = "0022";
    };
  };

  # Its state is where libvirt had it, for a version that still does.
  systemd.services."losos-machine-tpm@" = {
    description = "The TPM of the machine %I";
    path = [ pkgs.swtpm ];
    environment.XDG_CONFIG_HOME = "/run/losos-machine-tpm/%i";
    serviceConfig = confined // {
      Type = "exec";
      Slice = "machine.slice";
      ExecStartPre = [
        "+${keeper} tpm %i"
        "${lib.getExe' pkgs.swtpm "swtpm_setup"} --tpm2 --tpmstate dir:///run/tpm --createek --not-overwrite"
      ];
      # It ends when QEMU lets go of it.
      ExecStart = "${lib.getExe pkgs.swtpm} socket --tpm2 --terminate --tpmstate dir=/run/tpm,mode=0600 --ctrl type=unixio,path=/run/losos-machine-tpm/%i/tpm.sock,mode=0600";
      ExecStopPost = "+${keeper} tpm-ended %i";
      DynamicUser = true;
      RuntimeDirectory = "losos-machine-tpm/%i";
      RuntimeDirectoryMode = "0700";
      BindPaths = "/run/losos-machine-tpm-state/%i:/run/tpm";
      PrivateNetwork = true;
      PrivateDevices = true;
      RestrictAddressFamilies = [ "AF_UNIX" ];
      MemoryDenyWriteExecute = true;
      UMask = "0077";
    };
  };
}
