# What a BusyBox machine can be given (busybox-guests.nix): the options of
# one losos.busyboxGuests.<name>, as a module of its submodule.
{ lib, ... }:

{
  options = {
    init = lib.mkOption {
      type = lib.types.str;
      description = ''
        The command line /init execs once the machine is up, as PID 1:
        the program the machine is for. It reaps no children unless it
        does so itself, so one that starts others should.
      '';
    };
    packages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
      description = "Packages whose bin is on PATH, with their closures.";
    };
    modules = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = ''
        Host kernel modules /init loads, with what they need; virtio's,
        vsock's and 9p's are always there. A device the machine is given later
        loads its own driver through mdev, if the driver is among
        these or a share brings the host's modules.
      '';
    };
    shares = lib.mkOption {
      type = lib.types.listOf (
        lib.types.submodule {
          options = {
            source = lib.mkOption {
              type = lib.types.str;
              description = "The host directory.";
            };
            writable = lib.mkOption {
              type = lib.types.bool;
              default = false;
              description = ''
                Whether the machine may write to it, for state it keeps
                across starts, such as the Bluetooth machine's pairings.
              '';
            };
            target = lib.mkOption {
              type = lib.types.str;
              description = "Where the machine mounts it.";
            };
            tag = lib.mkOption {
              type = lib.types.str;
              description = "The 9p mount tag, at most 31 bytes.";
            };
          };
        }
      );
      default = [ ];
      description = ''
        Host directories the machine mounts over 9p, read-only unless
        they say otherwise: the host's firmware, which no initrd could
        hold all of, or a directory for state.
        service-machines.nix gives its QEMU the matching ones.
      '';
    };
    moduleDir = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = ''
        Where modprobe looks once the shares are mounted, such as a
        share of the host's modules, for a machine given devices whose
        drivers nobody can name at build time. The initrd's own modules
        load first either way, 9p's among them.
      '';
    };
    firmwarePath = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Where the kernel looks for firmware first (firmware_class.path).";
    };
    fromHostStore = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Whether the machine runs its programs from the host's store,
        which service-machines.nix shares read-only as `nix-store`,
        rather than from copies in its initrd. Its initrd is then a
        static BusyBox and the few modules that mount the share, a few
        MiB, where a closure would be unpacked into memory the machine
        never gets back.
      '';
    };
    files = lib.mkOption {
      type = lib.types.attrsOf lib.types.path;
      default = { };
      description = ''
        Files linked into the initrd by their path there, such as
        "/etc/init.d/10-network" for a step /init runs before the
        machine's program.
      '';
    };
    kicksecure = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = ''
          Whether the machine is hardened the way Kicksecure hardens a
          system (nixos/guest/kicksecure-settings.nix): its kernel
          command line, its sysctls, and its rarely used kernel
          modules never loading.
        '';
      };
      allowModules = lib.mkOption {
        type = lib.types.listOf lib.types.str;
        default = [ ];
        description = ''
          Modules Kicksecure disables or blacklists that this machine
          loads anyway, such as the network shares machine's cifs and
          nfs.
        '';
      };
      sysctl = lib.mkOption {
        type = lib.types.attrsOf (lib.types.either lib.types.int lib.types.str);
        default = { };
        description = ''
          Sysctls the machine sets in place of Kicksecure's, such as the
          network machine's, which answers the host's pings.
        '';
      };
    };
    build = lib.mkOption {
      type = lib.types.attrs;
      readOnly = true;
      description = ''
        The machine's kernel, initrd and command line, and `hostPaths`:
        what it runs from the host's store, which the host's closure
        keeps.
      '';
    };
  };
}
