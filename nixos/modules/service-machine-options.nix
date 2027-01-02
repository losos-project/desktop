# What a module says of a service machine it declares (service-machines.nix).
{ lib, ... }:

{
  options.losos.serviceMachines = lib.mkOption {
    default = { };
    description = ''
      The machines the OS runs parts of itself in, by name: each boots from
      the host's store and is started by losos-service-machine-<name>.service.
    '';
    type = lib.types.attrsOf (
      lib.types.submodule {
        options = {
          module = lib.mkOption {
            type = lib.types.deferredModule;
            default = { };
            description = "Its NixOS configuration, on top of nixos/guest/service.nix.";
          };
          busybox = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "sys-net";
            description = ''
              The losos.busyboxGuests machine it boots instead of a NixOS
              system, whose shares it is given; `module` is unused then.
            '';
          };
          folders = lib.mkOption {
            type = lib.types.attrsOf lib.types.path;
            default = { };
            description = ''
              Host folders it may read over 9p, by tag. QEMU opens them as the
              machine's user, losos-vm-<name>.
            '';
          };
          takesFolders = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = ''
              Whether it is handed folders while it runs, each from a
              virtiofsd (src/losos-vm's folder.rs).
            '';
          };
          xhci = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = ''
              Whether it has a USB controller, for up to 15 USB devices handed
              to it while it runs.
            '';
          };
          title = lib.mkOption {
            type = lib.types.str;
            description = "What it is, in a few words: its unit's description.";
          };
          memory = lib.mkOption {
            type = lib.types.ints.positive;
            default = 256;
            description = "Its memory in MiB.";
          };
          cpus = lib.mkOption {
            type = lib.types.ints.positive;
            default = 1;
            description = "Its virtual CPUs.";
          };
          stateSize = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "256M";
            description = ''
              The size of its state disk, /dev/vda in the machine, kept under
              /var/lib/losos-service-machines/<name>; none without.
            '';
          };
          interfaces = lib.mkOption {
            default = [ ];
            description = "Its network cards, in order.";
            type = lib.types.listOf (
              lib.types.submodule {
                options = {
                  bridge = lib.mkOption {
                    type = lib.types.str;
                    description = "The host's bridge it is on.";
                  };
                  mac = lib.mkOption {
                    type = lib.types.str;
                    description = "Its MAC address, which the machine knows the card by.";
                  };
                };
              }
            );
          };
          whenStopped = lib.mkOption {
            type = lib.types.enum [
              "restart"
              "stop"
            ];
            default = "stop";
            description = ''
              What happens when the machine stops by itself (it powered off,
              or its QEMU ended): started again, for a machine the host
              cannot do without, or left off, for a lazy machine that powers
              off when idle and is started again when needed.
            '';
          };
          asksToStop = lib.mkOption {
            type = lib.types.bool;
            default = true;
            description = ''
              Whether its power button is pressed first and it has a minute to
              shut down. Off, QEMU is ended at once: for a machine that has
              nothing to save and nothing that hears the button.
            '';
          };
          cid = lib.mkOption {
            type = lib.types.nullOr lib.types.ints.unsigned;
            default = null;
            description = "A fixed vsock address, for a host that talks to it; none without.";
          };
        };
      }
    );
  };
}
