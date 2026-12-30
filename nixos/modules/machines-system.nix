# The machines that the host makes by itself (losos.machines.system), from
# the templates of machines.nix, once each at the first boot.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  templates = config.system.build.machineTemplates;

  # The machines the host makes by itself (losos.machines.system), with
  # what `losos-machine create` is told of each.
  systemMachines = lib.mapAttrsToList (
    name: machine:
    lib.escapeShellArgs (
      [
        name
        "${templates}/share/losos/machines/${machine.template}.qcow2"
        "--label"
        machine.label
      ]
      ++ lib.optionals (machine.memory != null) [
        "--memory"
        (toString machine.memory)
      ]
      ++ lib.optionals (machine.disk != null) [
        "--disk"
        (toString machine.disk)
      ]
    )
  ) config.losos.machines.system;
in
{
  assertions = lib.mapAttrsToList (name: machine: {
    assertion =
      config.losos.machines.guests ? ${machine.template}
      || config.losos.machines.foreignTemplates ? ${machine.template};
    message = "losos.machines.system.${name}: there is no template ${machine.template} in losos.machines.guests or losos.machines.foreignTemplates";
  }) config.losos.machines.system;

  # Makes losos.machines.system's machines with losos-machine, as root.
  # Which machines it made is kept in its state directory, so one its owner
  # removed in the Machines app stays removed.
  # Without the templates in the image there is nothing to make them from.
  systemd.services.losos-system-machines =
    lib.mkIf (config.losos.machines.system != { } && config.losos.machines.templates)
      {
        description = "Make the machines the system runs parts of itself in";
        wantedBy = [ "multi-user.target" ];
        after = [
          "dbus.socket"
          "losos-machines-carry.service"
        ];
        path = [
          pkgs.losos-machine
          pkgs.coreutils
        ];
        environment.NO_COLOR = "1";
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
          StateDirectory = "losos-machines";
          StateDirectoryMode = "0700";
        };
        script = ''
          mkdir -p "$STATE_DIRECTORY/made"
          exists() { [ -e "/var/lib/losos-machine-definitions/$1/machine.xml" ]; }

          make_machine() {
            name=$1
            shift
            if exists "$name" || [ -e "$STATE_DIRECTORY/made/$name" ]; then
              return 0
            fi
            image=$1
            shift
            losos-machine create "$name" --image "$image" "$@"
            touch "$STATE_DIRECTORY/made/$name"
          }
          ${lib.concatMapStrings (args: "make_machine ${args}\n") systemMachines}

          # Every start, since a machine made before it was the OS's is not
          # marked.
          ${lib.concatStrings (
            lib.mapAttrsToList (
              name: machine:
              lib.optionalString machine.service ''
                ! exists ${lib.escapeShellArg name} || losos-machine service ${lib.escapeShellArg name}
              ''
            ) config.losos.machines.system
          )}
        '';
      };
}
