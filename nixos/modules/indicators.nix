# Icons in derisk's top bar for units of the system, each with a drawing for
# every state the unit can be in (docs/derisk-session.md).
{ config, lib, ... }:

let
  inherit (lib) mkOption types;
  state = types.submodule {
    options = {
      status = mkOption {
        type = types.str;
        example = "Updating";
        description = "How the unit's status starts in this state.";
      };
      label = mkOption {
        type = types.nullOr types.str;
        default = null;
        description = "What the icon says then. When this is null, it says the status.";
      };
      svg = mkOption {
        type = types.path;
        description = ''
          Its drawing, of which the bar takes only the shape. `{percent}` in it
          stands for the percentage in the status.
        '';
      };
    };
  };
in
{
  options.losos.indicators = mkOption {
    default = { };
    description = ''
      The icons that the top bar has for units of the system. One shows while a
      unit of it runs and its status (`systemctl status`) starts as one of the
      states says. The unit needs `NotifyAccess=` to have a status.
    '';
    type = types.attrsOf (
      types.submodule {
        options = {
          units = mkOption {
            type = types.listOf types.str;
            example = [ "systemd-sysupdate-update.service" ];
            description = "The units that it stands for.";
          };
          states = mkOption {
            type = types.listOf state;
            description = "The states it shows, of which the first that fits counts.";
          };
          opens = mkOption {
            type = types.nullOr (types.attrsOf types.str);
            default = null;
            example = {
              app = "org.derisk.settings";
              action = "system";
            };
            description = "The app, and the action of its desktop file, that picking it opens.";
          };
        };
      }
    );
  };

  config.environment.etc = lib.mapAttrs' (
    name: indicator:
    lib.nameValuePair "derisk/indicators/${name}.json" { text = builtins.toJSON indicator; }
  ) config.losos.indicators;
}
