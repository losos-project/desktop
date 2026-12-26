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
        requires = [ "libvirt-defaults.service" ];
        after = [ "libvirt-defaults.service" ];
        path = [
          pkgs.losos-machine
          config.virtualisation.libvirtd.package
          pkgs.coreutils
          pkgs.gnused
        ];
        environment = {
          LIBVIRT_DEFAULT_URI = "qemu:///system";
          NO_COLOR = "1";
        };
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
          StateDirectory = "losos-machines";
          StateDirectoryMode = "0700";
        };
        script = ''
          mkdir -p "$STATE_DIRECTORY/made"

          make_machine() {
            name=$1
            shift
            if virsh -q dominfo "$name" >/dev/null 2>&1 || [ -e "$STATE_DIRECTORY/made/$name" ]; then
              return 0
            fi
            image=$1
            shift
            losos-machine create "$name" --image "$image" "$@"
            touch "$STATE_DIRECTORY/made/$name"
          }
          ${lib.concatMapStrings (args: "make_machine ${args}\n") systemMachines}

          # The machine's metadata, with <service> added: every start, since a
          # machine made before it was the OS's has none.
          mark_service() {
            local ns=https://losos-project.github.io/xmlns/pm-machine/1 xml
            xml=$(virsh -q metadata "$1" "$ns" 2>/dev/null) || return 0
            case $xml in *"<service>"*) return 0 ;; esac
            # virsh prints the metadata without the prefix libvirt stored it
            # under, as <machine>...</machine>, so there is nothing to carry
            # over, and --key must still be given: an empty one is rejected.
            # libvirt prefixes the element and its children with it.
            xml=$(printf '%s\n' "$xml" | sed 's|</machine>|<service>true</service></machine>|')
            virsh -q metadata "$1" "$ns" --key pm --set "$xml" --config >/dev/null
          }
          ${lib.concatStrings (
            lib.mapAttrsToList (
              name: machine: lib.optionalString machine.service "mark_service ${lib.escapeShellArg name}\n"
            ) config.losos.machines.system
          )}
        '';
      };
}
