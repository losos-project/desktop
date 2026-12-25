# The unit of a service machine that runs without libvirt (service-machines.nix,
# `libvirt = false`): systemd starts QEMU itself, as a user that is only this
# machine's, and confines it. docs/hypervisor.md, "A machine without libvirt".
#
#  - QEMU has no capabilities, sees no home and writes nowhere but in its own
#    /tmp. Of the devices it can open /dev/kvm: systemd opens /dev/vhost-vsock
#    for it, so only this unit can take a vsock address.
#  - The kernel gives an address to one machine at a time. Which machine has it
#    is in /run/losos-machines, where root puts the machine's definition before
#    QEMU starts and removes it once QEMU has ended (losos-machines, in the code
#    LosOS and Desktop share, reads it).
#  - There is no monitor socket: nobody can have this QEMU open a file or a
#    device after it started. To stop it is to end it, so it may have no disk.
{
  boot,
  metadata,
  ofUnits,
  uuid,
}:
{
  config,
  lib,
  pkgs,
  utils,
  ...
}:

let
  records = "/run/losos-machines";
  user = name: "losos-vm-${name}";

  # What libvirt would say of the machine, as far as anything here asks.
  definition =
    name: machine:
    pkgs.writeText "${name}.xml" ''
      <domain type='kvm'>
        <name>${name}</name>
        <uuid>${uuid name}</uuid>
        <title>${machine.title}</title>
        ${metadata}
        <memory unit='MiB'>${toString machine.memory}</memory>
        <vcpu>${toString machine.cpus}</vcpu>
        <devices>
          <vsock model='virtio'>
            <cid auto='no' address='${toString machine.cid}'/>
          </vsock>
        </devices>
      </domain>
    '';

  # QEMU's command line for one.
  qemu = import ./service-machine-qemu-args.nix { inherit config lib boot; };

  unit = name: machine: {
    description = machine.title;
    after = [ "systemd-tmpfiles-setup.service" ];
    serviceConfig = {
      Type = "exec";
      # Root's part, the `+`: say that the machine runs, and that it does not.
      ExecStartPre = "+${lib.getExe' pkgs.coreutils "install"} -m 0644 ${definition name machine} ${records}/${name}.xml";
      ExecStart = utils.escapeSystemdExecArgs (qemu name machine);
      ExecStopPost = "+${lib.getExe' pkgs.coreutils "rm"} -f ${records}/${name}.xml";
      TimeoutStopSec = 10;

      User = user name;
      SupplementaryGroups = [ "kvm" ];
      OpenFile = "/dev/vhost-vsock:vsock";
      DevicePolicy = "closed";
      # The vsock device is here for systemd to open it: QEMU's user may not,
      # as it is root's (libvirt.nix).
      DeviceAllow = [
        "/dev/kvm rw"
        "/dev/vhost-vsock rw"
      ];
      CapabilityBoundingSet = "";
      NoNewPrivileges = true;
      PrivateNetwork = true;
      RestrictAddressFamilies = [ "AF_UNIX" ];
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
      UMask = "0077";
    };
  };
in
{
  config = lib.mkIf (ofUnits != { }) {
    assertions = lib.mapAttrsToList (name: machine: {
      assertion =
        machine.cid != null
        && machine.interfaces == [ ]
        && machine.stateSize == null
        && machine.busybox == null
        && !machine.xhci
        && machine.extraDevices == "";
      message = "losos.serviceMachines.${name}: a machine without libvirt has a vsock address, and no network card, disk or device.";
    }) ofUnits;

    users.users = lib.mapAttrs' (
      name: machine:
      lib.nameValuePair (user name) {
        isSystemUser = true;
        group = user name;
        description = machine.title;
      }
    ) ofUnits;
    users.groups = lib.mapAttrs' (name: _: lib.nameValuePair (user name) { }) ofUnits;

    systemd.tmpfiles.rules = [ "d ${records} 0755 root root -" ];

    systemd.services =
      lib.mapAttrs' (
        name: machine: lib.nameValuePair "losos-service-machine-${name}" (unit name machine)
      ) ofUnits
      // {
        # libvirt keeps the definition a version before this one gave it, and
        # the desktop would list the machine twice.
        losos-service-machines-left-libvirt = {
          description = "Have libvirt forget the machines it no longer runs";
          wantedBy = [ "multi-user.target" ];
          requires = [ "libvirtd.service" ];
          after = [ "libvirtd.service" ];
          path = [ config.virtualisation.libvirtd.package ];
          environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
          serviceConfig.Type = "oneshot";
          script = lib.concatMapStrings (name: ''
            if virsh -q dominfo ${name} >/dev/null 2>&1; then virsh -q undefine ${name}; fi
          '') (lib.attrNames ofUnits);
        };
      };
  };
}
