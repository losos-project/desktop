# The machines on this computer: org.losos.Machines on the system bus, which
# keeps their definitions, and the unit that runs each one
# (machine-unit.nix). docs/hypervisor.md, "Who keeps the machines".
#
# Which machines there are, everyone may read: the definitions are in
# /var/lib/losos-machine-definitions, and what runs is in /run/losos-machines.
# What changes one is asked over the bus, and polkit says who may: an
# administrator's programs may make, start and stop machines as they like, but
# giving one a disk, a file, a folder or a device of the computer's takes a
# password each time. Whoever may do that is root.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  keeper = lib.getExe pkgs.losos-machine-keeper;
  definitions = "/var/lib/losos-machine-definitions";
in
{
  imports = [
    ./machine-keeper-bus.nix
    ./machine-unit.nix
    ./vsock.nix
  ];

  systemd.tmpfiles.settings."10-losos-machine-keeper" =
    lib.genAttrs
      [
        definitions
        "/run/losos-machines"
        "/run/losos-machine-screens"
      ]
      (_: {
        d = {
          mode = "0755";
          user = "root";
          group = "root";
        };
      })
    // {
      # Its machines' disks, where libvirt kept them. Whoever knows a disk's
      # name can still not open it.
      "/var/lib/libvirt/images".d = {
        mode = "0711";
        user = "root";
        group = "root";
      };
    };

  systemd.services.losos-machine-keeper = {
    description = "Keep the machines on this computer";
    path = [
      config.systemd.package
      pkgs.acl
      pkgs.coreutils
      pkgs.qemu-utils
    ];
    serviceConfig = {
      Type = "dbus";
      BusName = "org.losos.Machines";
      ExecStart = "${keeper} serve";
      # Root, as it writes what root reads and lets people at a machine's
      # screen. It starts no QEMU itself, and reads nothing a machine wrote.
      CapabilityBoundingSet = [
        "CAP_DAC_OVERRIDE"
        "CAP_FOWNER"
      ];
      ProtectSystem = "strict";
      ReadWritePaths = [
        definitions
        "/run"
        "/var/lib/libvirt"
      ];
      ProtectHome = true;
      PrivateTmp = true;
      PrivateNetwork = true;
      PrivateDevices = true;
      ProtectClock = true;
      ProtectControlGroups = true;
      ProtectHostname = true;
      ProtectKernelLogs = true;
      ProtectKernelModules = true;
      ProtectKernelTunables = true;
      LockPersonality = true;
      MemoryDenyWriteExecute = true;
      NoNewPrivileges = true;
      RestrictAddressFamilies = [ "AF_UNIX" ];
      RestrictNamespaces = true;
      RestrictRealtime = true;
      RestrictSUIDSGID = true;
      SystemCallArchitectures = "native";
      SystemCallFilter = [ "@system-service" ];
      UMask = "0022";
    };
  };

  # The machines that libvirt kept come along, each once, before libvirtd
  # could start one. Not the OS's own, which are units (service-machines.nix),
  # nor the gaming machine, which is still libvirt's (gaming.nix).
  systemd.services.losos-machines-carry = {
    description = "Take over the machines that libvirt kept";
    wantedBy = [ "multi-user.target" ];
    before = [
      "libvirtd.service"
      "losos-machine-keeper.service"
      "losos-machines-resume.service"
    ];
    after = [ "systemd-tmpfiles-setup.service" ];
    unitConfig.ConditionPathExists = "/var/lib/libvirt/qemu";
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = toString (
        [
          keeper
          "carry"
          "gaming"
        ]
        ++ lib.attrNames (config.losos.serviceMachines or { })
      );
    };
  };

  # What ran when the computer was turned off runs again, and what someone
  # marked to start with it. Turned off, each is asked to shut down
  # (machine-unit.nix), all at once.
  systemd.services.losos-machines-resume = {
    description = "Start the machines that ran before";
    wantedBy = [ "multi-user.target" ];
    after = [
      "losos-machines-carry.service"
      "losos-bridge-virbr0.service"
      "losos-machine-labels.service"
    ];
    path = [ config.systemd.package ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = "${keeper} resume";
    };
  };
}
