# Service machines: the machines the OS runs parts of itself in, such as
# schizo mode's Tor gateway (schizo.nix) and the network machine
# (network-machine.nix), rather than the machines a person makes
# (machines.nix). Each is either a NixOS system of its own, evaluated here
# with the image's package set and kernel, and booted from the host's store
# (nixos/guest/service.nix says how), or a BusyBox machine
# (busybox-guests.nix) booted from its initrd; either way it needs no disk
# image and is updated with the OS.
#
# Each is a unit, losos-service-machine-<name>.service, that runs QEMU as a
# user of the machine's own. Nothing starts that unit by itself: the module
# that declares one says when it runs, with wantedBy, partOf and the like on
# it. They are the OS's, not a person's, so the Machines app does not show
# them: their pm metadata says `service`, which derisk-machines skips.
#
# They are lazy: nothing starts one before it is needed, its state disk is
# made the first time it starts, and its balloon reports the pages it
# frees, which the host takes back, so an idle one holds little memory.
#
# service-machine-options.nix is what a module says of a machine,
# service-machine-boot.nix what one boots, service-machine-unit.nix its unit,
# and passthrough.nix the PCI devices it is given.
{
  config,
  lib,
  pkgs,
  utils,
  modulesPath,
  ...
}:

let
  machines = config.losos.serviceMachines;
  inherit
    (import ./service-machine-boot.nix {
      inherit
        config
        lib
        pkgs
        modulesPath
        ;
    })
    system
    boot
    ;
  user = name: "losos-vm-${name}";

  # The same at every start, as whoever knows a machine knows it by this.
  uuid =
    name:
    let
      h = builtins.hashString "sha256" "losos-service-machine-${name}";
      p = start: len: builtins.substring start len h;
    in
    "${p 0 8}-${p 8 4}-${p 12 4}-${p 16 4}-${p 20 12}";

  readable = path: {
    inherit path;
    writable = false;
  };
  # A BusyBox machine's shares, which it mounts by tag.
  shares =
    machine:
    lib.optionals (machine.busybox != null) config.losos.busyboxGuests.${machine.busybox}.shares;

  unit =
    name: machine:
    import ./service-machine-unit.nix
      {
        inherit
          config
          lib
          pkgs
          utils
          ;
      }
      {
        inherit name;
        inherit (machine)
          title
          memory
          cpus
          cid
          interfaces
          xhci
          virtiofs
          stateSize
          whenStopped
          ;
        user = user name;
        uuid = uuid name;
        boot = boot name machine;
        asksToStop = true;
        disk = lib.mapNullable (_: "/var/lib/losos-service-machines/${name}/state.qcow2") machine.stateSize;
        passthrough = machine.passthrough.pciClasses != [ ];
        folders = {
          nix-store = readable "/nix/store";
        }
        // lib.mapAttrs (_: readable) machine.folders
        // lib.listToAttrs (
          map (share: {
            name = share.tag;
            value = {
              path = share.source;
              writable = share.writable or false;
            };
          }) (shares machine)
        );
      };
in
{
  imports = [
    ./service-machine-options.nix
    ./passthrough.nix
    ./service-machines-left-libvirt.nix
  ];

  config = {
    users.users = lib.mapAttrs' (
      name: machine:
      lib.nameValuePair (user name) {
        isSystemUser = true;
        group = user name;
        description = machine.title;
      }
    ) machines;
    users.groups = lib.mapAttrs' (name: _: lib.nameValuePair (user name) { }) machines;

    # Which machines run, for whoever asks who is calling.
    systemd.tmpfiles.rules = [ "d /run/losos-machines 0755 root root -" ];

    systemd.services = lib.mapAttrs' (
      name: machine: lib.nameValuePair "losos-service-machine-${name}" (unit name machine)
    ) machines;

    # The device its cards are made of.
    boot.kernelModules = [ "tun" ];

    system.build.serviceMachines = lib.mapAttrs (
      name: machine:
      if machine.busybox != null then
        pkgs.linkFarm "losos-service-machine-${name}" {
          inherit (boot name machine) kernel initrd;
        }
      else
        (system name machine.module).system.build.toplevel
    ) machines;
  };
}
