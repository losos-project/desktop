# Service machines: the machines the OS runs parts of itself in, such as
# schizo mode's Tor gateway (schizo.nix) and the network machine
# (network-machine.nix), rather than the machines a person makes
# (machines.nix). Each is either a NixOS system of its own, evaluated here
# with the image's package set and kernel, and booted from the host's store
# (nixos/guest/service.nix says how), or a BusyBox machine
# (busybox-guests.nix) booted from its initrd; either way it needs no disk
# image and is updated with the OS.
#
# Each, unless it says `libvirt = false` (service-machine-qemu.nix), is a
# libvirt domain like any other, defined again from this image at every
# start of its unit, losos-service-machine-<name>.service. Nothing starts
# that unit by itself: the module that declares one says when it runs, with
# wantedBy, partOf and the like on it. They are the OS's, not a person's, so
# the Machines app does not show them: their pm metadata says `service`,
# which derisk-machines skips.
#
# They are lazy: nothing starts one before it is needed, its state disk is
# made the first time it starts, and its balloon reports the pages it
# frees, which the host takes back, so an idle one holds little memory.
#
# service-machine-options.nix is what a module says of a machine,
# service-machine-domain.nix what one boots and its libvirt domain, and
# service-machine-qemu.nix the unit of one that runs without libvirt.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  libvirt = config.virtualisation.libvirtd.package;
  watch = import ./service-machine-watch.nix { inherit pkgs libvirt; };
  stateDir = name: "/var/lib/losos-service-machines/${name}";
  # The same UUID at every definition: libvirt takes a definition without
  # one as a new domain, and refuses it while the old one of that name
  # exists, so a machine that stopped could never be defined again.
  uuid =
    name:
    let
      h = builtins.hashString "sha256" "losos-service-machine-${name}";
      p = start: len: builtins.substring start len h;
    in
    "${p 0 8}-${p 8 4}-${p 12 4}-${p 16 4}-${p 20 12}";
  runDir = name: "/run/losos-service-machines/${name}";

  inherit
    (import ./service-machine-domain.nix {
      inherit
        config
        lib
        pkgs
        modulesPath
        stateDir
        uuid
        ;
    })
    system
    boot
    domain
    metadata
    ;

  # libvirt's, and those whose unit runs QEMU itself.
  ofLibvirt = lib.filterAttrs (_: machine: machine.libvirt) config.losos.serviceMachines;
  ofUnits = lib.filterAttrs (_: machine: !machine.libvirt) config.losos.serviceMachines;

  unit = name: machine: {
    description = machine.title;
    requires = [ "libvirtd.service" ];
    # libvirt-guests saves what runs at shutdown and starts it again at boot,
    # for a person's own machines. After it, this one is stopped before that
    # looks; beside it, both started the machine and this unit failed, which
    # also cost the start its good mark (boot.nix).
    after = [
      "libvirtd.service"
      "libvirt-guests.service"
    ];
    path = [
      libvirt
      pkgs.qemu-utils
      pkgs.coreutils
      pkgs.gnused
      pkgs.gawk
    ];
    environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      StateDirectory = "losos-service-machines/${name}";
      # QEMU, as libvirt's own user, opens the disk inside, which is that
      # user's alone.
      StateDirectoryMode = "0711";
    };
    # Defined again at every start from this image's definition, so an
    # update's machine is the one that starts. KVM when the host has it;
    # QEMU's emulation of its own CPU otherwise. Devices only known at boot,
    # such as a network card handed to the machine, are whatever other
    # units left in its run directory's devices/ before this one started;
    # not a RuntimeDirectory=, which would be emptied when this stops while
    # they stay started.
    script = ''
      run=${runDir name}
      mkdir -p "$run/devices"
      ${lib.optionalString (machine.stateSize != null) ''
        disk=${stateDir name}/state.qcow2
        [ -e "$disk" ] || qemu-img create -q -f qcow2 "$disk" ${machine.stateSize}
        # qemu-img lets everyone read it, and the folder is not closed.
        chmod 0600 "$disk"
      ''}
      if [ -e /dev/kvm ]; then
        type=kvm cpu="<cpu mode='host-passthrough'/>"
      else
        type=qemu cpu="<cpu mode='maximum'/>"
      fi
      sed -e "s|@TYPE@|$type|" -e "s|@CPU@|$cpu|" ${domain name machine} |
        awk -v devices="$run/devices" '
          /@DEVICES@/ {
            while (("ls " devices "/*.xml 2>/dev/null" | getline file) > 0)
              while ((getline line < file) > 0) print line
            next
          }
          { print }
        ' > "$run/domain.xml"
      virsh -q define "$run/domain.xml" >/dev/null
      if [ "$(virsh -q domstate ${name})" != running ]; then
        # Never from a saved state, which is the definition before this one.
        virsh -q managedsave-remove ${name}
        virsh -q start ${name}
      fi
    '';
    # Asked to shut down, then stopped if it has not within half a minute.
    preStop = ''
      virsh -q shutdown ${name} || true
      for _ in $(seq 30); do
        [ "$(virsh -q domstate ${name} || echo running)" = running ] || exit 0
        sleep 1
      done
      virsh -q destroy ${name} || true
    '';
  };
in
{
  imports = [
    ./service-machine-options.nix
    (import ./service-machine-qemu.nix {
      inherit
        boot
        metadata
        ofUnits
        uuid
        ;
    })
  ];

  config = {
    systemd.services =
      lib.mapAttrs' (
        name: machine: lib.nameValuePair "losos-service-machine-${name}" (unit name machine)
      ) ofLibvirt
      // lib.mapAttrs' (
        name: machine: lib.nameValuePair "losos-service-machine-${name}-watch" (watch name machine)
      ) ofLibvirt
      // {
        # Its list of what ran at shutdown can still name these machines: a
        # version before the ordering above left it, or one's unit had failed.
        # Started from it, one fails its unit again, and so at every start.
        libvirt-guests.preStart = ''
          list=/var/lib/libvirt/libvirt-guests
          [ ! -f "$list" ] || ${lib.getExe pkgs.gnused} -i ${
            lib.concatMapStringsSep " " (name: "-e 's/ ${uuid name}//g'") (
              lib.attrNames config.losos.serviceMachines
            )
          } "$list"
        '';
      };

    system.build.serviceMachines = lib.mapAttrs (
      name: machine:
      if machine.busybox != null then
        pkgs.linkFarm "losos-service-machine-${name}" {
          inherit (boot name machine) kernel initrd;
        }
      else
        (system name machine).system.build.toplevel
    ) config.losos.serviceMachines;
  };
}
