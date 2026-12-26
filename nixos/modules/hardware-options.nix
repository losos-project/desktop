# The rules that choose a machine's drivers at boot (hardware.nix), as
# modules write them.
{ lib, ... }:

let
  inherit (lib) mkOption types;
in
{
  options.losos.hardware.rules = mkOption {
    default = { };
    description = ''
      Choices a generic image can only make on the machine. A rule matches on
      any of three selectors, all of which must hold: a device facter lists
      under one of `classes` (from `vendor`, and optionally only some IDs),
      the hypervisor facter detected (`virtualisation`), and the CPU's vendor
      (`cpuVendor`). When it matches, it loads modules, keeps others off the
      device, names what to load if its driver does not come up, and sets
      flags, which units that only make sense on that hardware test with
      ConditionPathExists=/run/losos/hardware/flags/<flag>. Most drivers need
      no rule, since udev loads the one the kernel names for a device.
    '';
    type = types.attrsOf (
      types.submodule {
        options = {
          classes = mkOption {
            type = types.listOf types.str;
            default = [ ];
            example = [ "graphics_card" ];
            description = "The classes nixos-facter may list a matching device under.";
          };
          vendor = mkOption {
            type = types.nullOr types.ints.u16;
            default = null;
            description = "The PCI or USB vendor ID of a matching device.";
          };
          devicesFile = mkOption {
            type = types.nullOr types.path;
            default = null;
            description = ''
              IDs that match, as a JSON array in a file read at boot, for
              lists that are build products: device IDs of `vendor`'s, as
              numbers or hex strings, or "vvvv:dddd" pairs. When null, any
              device in the classes from `vendor` matches.
            '';
          };
          virtualisation = mkOption {
            type = types.nullOr (types.listOf types.str);
            default = null;
            example = [ "none" ];
            description = "facter's virtualisation values that match; none is bare metal.";
          };
          cpuVendor = mkOption {
            type = types.nullOr types.str;
            default = null;
            example = "GenuineIntel";
            description = "The CPU vendor string that matches.";
          };
          load = mkOption {
            type = types.listOf types.str;
            default = [ ];
            description = "Modules to load, by name.";
          };
          blacklist = mkOption {
            type = types.listOf types.str;
            default = [ ];
            description = "Modules udev must not load for the device.";
          };
          fallback = mkOption {
            type = types.listOf types.str;
            default = [ ];
            description = "Modules to load when one of load did not.";
          };
          flags = mkOption {
            type = types.listOf types.str;
            default = [ ];
            description = "Flags written to /run/losos/hardware/flags.";
          };
          reserve = mkOption {
            type = types.listOf types.str;
            default = [ ];
            description = ''
              Modules only this rule may have loaded, blacklisted at boot when
              it does not match. Not a blacklist in boot.blacklistedKernelModules:
              systemd-modules-load honours blacklists even for the modules it
              loads by name, so the rule could never load them.
            '';
          };
        };
      }
    );
  };
}
