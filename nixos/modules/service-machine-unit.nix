# The unit of a machine of the OS's own (service-machines.nix, and
# peripherals-disposables.nix for the ones devices get): systemd starts QEMU
# itself, as a user that is only this machine's, and confines it.
# docs/hypervisor.md, "LosOS's own machines".
#
#  - QEMU has no capabilities, sees no home and writes nowhere but in its own
#    /tmp, its state disk and a folder it is told it may write. Of the devices
#    it can open /dev/kvm: systemd opens /dev/vhost-vsock for it, so only this
#    unit can take a vsock address.
#  - The kernel gives an address to one machine at a time. Which machine has it
#    is in /run/losos-machines, where root puts the machine's definition before
#    QEMU starts and removes it once QEMU has ended (losos-machines, in the code
#    LosOS and Desktop share, reads it).
#  - Its network cards are taps (service-machine-card.nix). QEMU can open those
#    that are its user's, and can make no socket but a unix one, so it reaches
#    the network only as the machine does.
#  - Its monitor, which can have this QEMU open a file, is a socket in a folder
#    that only its user and root reach.
#
# `machine` is what service-machine-qemu-args.nix reads, and its user, title,
# UUID and what to do when it stops. @CID@ in any of it is the unit's instance.
{
  config,
  lib,
  pkgs,
  utils,
}:
machine:
let
  coreutils = lib.getExe' pkgs.coreutils;
  card = import ./service-machine-card.nix { inherit lib pkgs; };
  instance = lib.replaceStrings [ "@CID@" ] [ "%i" ];
  record = "/run/losos-machines/${instance machine.name}.xml";
  hasCards = machine.interfaces != [ ];
  hasCid = machine.cid != null;

  # The machine's definition, as far as anything here asks.
  definition = pkgs.writeText "machine.xml" ''
    <domain type='kvm'>
      <name>${machine.name}</name>
      <uuid>${machine.uuid}</uuid>
      <title>${lib.escapeXML machine.title}</title>
      <metadata>
        <pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>
          <pm:label>black</pm:label>
          <pm:service>true</pm:service>
        </pm:machine>
      </metadata>
      <memory unit='MiB'>${toString machine.memory}</memory>
      <vcpu>${toString machine.cpus}</vcpu>
      <devices>${lib.optionalString hasCid ''

        <vsock model='virtio'>
          <cid auto='no' address='${toString machine.cid}'/>
        </vsock>''}
      </devices>
    </domain>
  '';
  says = pkgs.writeShellScript "losos-vm-runs" ''
    ${lib.getExe pkgs.gnused} "s/@CID@/$2/g" ${definition} |
      ${coreutils "install"} -m 0644 /dev/stdin "$1"
  '';

  disk = pkgs.writeShellScript "losos-vm-disk" ''
    [ -e ${machine.disk} ] ||
      exec ${lib.getExe' pkgs.qemu-utils "qemu-img"} create -q -f qcow2 ${machine.disk} ${machine.stateSize}
  '';
  cards = pkgs.writeShellScript "losos-vm-cards" (
    "set -e\n"
    + lib.concatMapStrings (
      c:
      card.make {
        inherit (machine) user;
        inherit (c) bridge mac;
      }
    ) machine.interfaces
  );
  noCards = pkgs.writeShellScript "losos-vm-no-cards" (
    lib.concatMapStrings (c: card.unmake c.mac) machine.interfaces
  );
in
{
  description = machine.title;
  after = [ "systemd-tmpfiles-setup.service" ];
  # One the host cannot do without is started again however often it stops.
  startLimitIntervalSec = lib.mkIf (machine.whenStopped == "restart") 0;
  serviceConfig = {
    Type = "exec";
    # Where every machine is, so that masking it keeps them all off.
    Slice = "machine.slice";
    # Root's part, the `+`: its cards, and to say that it runs.
    ExecStartPre =
      lib.optional (machine.disk != null) "${disk}"
      ++ lib.optional hasCards "+${cards}"
      ++ [ "+${says} ${record} %i" ];
    ExecStart = instance (
      utils.escapeSystemdExecArgs (
        import ./service-machine-qemu-args.nix { inherit lib pkgs card; } machine
      )
    );
    # Asked to shut down, then ended if it has not within half a minute.
    ExecStop = lib.mkIf machine.asksToStop "+${lib.getExe pkgs.losos-vm} stop ${machine.name}";
    ExecStopPost = [ "+${coreutils "rm"} -f ${record}" ] ++ lib.optional hasCards "+${noCards}";
    TimeoutStopSec = 40;
    Restart = lib.mkIf (machine.whenStopped == "restart") "always";
    RestartSec = 1;

    DynamicUser = lib.mkIf (machine.user == null) true;
    User = lib.mkIf (machine.user != null) machine.user;
    SupplementaryGroups = [ "kvm" ];
    OpenFile = lib.mkIf hasCid "/dev/vhost-vsock:vsock";
    RuntimeDirectory = "losos-vm/${instance machine.name}";
    RuntimeDirectoryMode = "0700";
    StateDirectory = lib.mkIf (machine.disk != null) "losos-service-machines/${machine.name}";
    StateDirectoryMode = "0700";
    ReadWritePaths = map (f: f.path) (lib.filter (f: f.writable) (lib.attrValues machine.folders));
    DevicePolicy = "closed";
    # The vsock device is here for systemd to open it: QEMU's user may not,
    # as it is root's (vsock.nix).
    DeviceAllow = [
      "/dev/kvm rw"
    ]
    ++ lib.optional hasCid "/dev/vhost-vsock rw"
    ++ lib.optional hasCards "/dev/net/tun rw";
    CapabilityBoundingSet = "";
    NoNewPrivileges = true;
    # A tap is opened where its bridge is.
    PrivateNetwork = !hasCards;
    # libusb listens for devices, though it is handed each one it uses.
    RestrictAddressFamilies = [ "AF_UNIX" ] ++ lib.optional machine.xhci "AF_NETLINK";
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
    LimitCORE = 0;
    RestrictNamespaces = true;
    RestrictRealtime = true;
    RestrictSUIDSGID = true;
    SystemCallArchitectures = "native";
    SystemCallFilter = [ "@system-service" ];
    UMask = "0077";
  };
}
