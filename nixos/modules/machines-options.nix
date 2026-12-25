# What modules can ask of the machine templates (machines.nix): which are
# built, which come from elsewhere, and which machines the host makes.
{ lib, ... }:

{
  options.losos.machines.guests = lib.mkOption {
    type = lib.types.attrsOf lib.types.deferredModule;
    description = ''
      The machine templates built from nixos/guest/common.nix, by name: each
      is a NixOS module that imports common.nix, and ships as
      share/losos/machines/<name>.qcow2, the name losos-machine records as a machine's
      template. A module that needs a machine of its own for something adds
      one here, as losos-boxes.nix's LosOS boxes machine does.
    '';
  };

  options.losos.machines.foreignTemplates = lib.mkOption {
    type = lib.types.attrsOf (
      lib.types.submodule {
        options = {
          file = lib.mkOption {
            type = lib.types.path;
            description = "The disk image the template ships as, qcow2.";
          };
          apps = lib.mkOption {
            type = lib.types.nullOr lib.types.lines;
            default = null;
            description = ''
              The <name>.apps listing, in losos-guest-run --list's form: one
              line per app, its desktop file ID, a tab, and its name. The
              desktop offers a machine's apps from it while the machine is
              off.
            '';
          };
        };
      }
    );
    default = { };
    description = ''
      Machine templates that are not NixOS guests of this flake, by name: a
      disk image another distribution built, shipped as
      share/losos/machines/<name>.qcow2 like the guests' and made into
      machines by losos.machines.system the same way. What the guest needs to
      fit the desktop is installed in the machine at its first boot, as the
      machines from an installer CD have it run by hand — the Linux tools CD's
      setup.sh, unattended (danube-machine.nix does it with cloud-init).
    '';
  };

  options.losos.machines.system = lib.mkOption {
    type = lib.types.attrsOf (
      lib.types.submodule {
        options = {
          template = lib.mkOption {
            type = lib.types.str;
            description = "The template it is made from, a name in losos.machines.guests.";
          };
          label = lib.mkOption {
            type = lib.types.enum [
              "red"
              "orange"
              "yellow"
              "green"
              "gray"
              "blue"
              "purple"
              "black"
            ];
            description = "The colour its windows are framed in.";
          };
          memory = lib.mkOption {
            type = lib.types.nullOr lib.types.ints.positive;
            default = null;
            description = "Its memory in MiB, or the default of `losos-machine create`.";
          };
          disk = lib.mkOption {
            type = lib.types.nullOr lib.types.ints.positive;
            default = null;
            description = "Its disk in GiB, or the default of `losos-machine create`.";
          };
          service = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = ''
              Whether it is the OS's rather than its owner's to manage: kept
              out of the Machines app, its apps still in the palette
              (`<pm:service>` in its metadata, which derisk reads).
            '';
          };
        };
      }
    );
    default = { };
    description = ''
      Machines the host makes by itself, by name, for a part of the OS that
      runs in a machine of its own rather than on the host, such as
      danube-machine.nix's browser machine. Each is made once, at the first
      boot that declares it, the way a person would make it with
      `losos-machine create`; one its owner has removed since is not made again.
    '';
  };

  options.losos.machines.templates = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Whether the image carries its machine templates. Off only where a
      system boots the image for something else: a template is a whole
      guest's store, and every disk built from the image copies it again.
    '';
  };
}
