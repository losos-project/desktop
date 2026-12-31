# The machine templates the image ships: disk images that a machine is made
# from (docs/hypervisor.md, "The guest template"), and the CDs of guest tools
# a machine that installs Windows or another distribution from its own CD is
# given beside it. The templates are losos.machines.guests: the LosOS guest
# (nixos/guest/default.nix), for a person's own apps, and whatever other
# modules add, such as losos-boxes.nix's LosOS boxes machine. Each is
# evaluated here as a NixOS system of its own with the image's package
# set, the way installer.nix evaluates the installer.
#
# Templates live under share/losos/machines, on XDG_DATA_DIRS, where derisk's
# Machines app looks for them, and `losos-machine create --image` takes them
# from there among the machines' disks. They are in /usr, covered by its
# verity hash like the rest of the OS, so a template is exactly what the
# release built; an update brings a new one, which new machines are made
# from while machines made earlier keep the template they were made from.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  # Each template is its own NixOS system, named after its attribute in
  # losos.machines.guests.
  guests = lib.mapAttrs (
    name: module:
    import "${modulesPath}/../lib/eval-config.nix" {
      system = null;
      modules = [
        module
        { losos.guest.name = name; }
        # The image's own package set, overlay and all, so a package the
        # host and the guests share is one store path and one build.
        { nixpkgs.pkgs = pkgs; }
      ];
    }
  ) config.losos.machines.guests;

  tools = import ./machines-tools.nix { inherit lib pkgs; };

  # In pieces of 256 KiB, zstd takes a tenth less than qcow2's own zlib does in
  # its 64, and QEMU unpacks it faster.
  packed = "compression_type=zstd,cluster_size=256k";

  # qcow2, compressed: the raw image is as large as a machine's whole disk,
  # and all but the store in it is empty. QEMU reads a compressed qcow2
  # as a backing file like any other, and losos-machine has it copied among
  # the machines' disks as it is.
  #
  # Beside each, <name>.apps: the apps the guest has when it is new, as its
  # own `losos-guest-run --list` would print them, read from the system
  # profile it boots. derisk offers a machine's apps while it is off from
  # the list the machine gave last, and before it has ever run, from this
  # one, so a machine made from a template has its apps in the palette at
  # once (derisk-machines' template_apps).
  templates =
    pkgs.runCommand "losos-machine-templates"
      {
        nativeBuildInputs = [
          pkgs.buildPackages.qemu-utils
          pkgs.buildPackages.gawk
          pkgs.buildPackages.gnused
        ];
      }
      (
        ''
          mkdir -p $out/share/losos/machines
        ''
        + lib.concatMapStrings (
          system:
          let
            inherit (system.config.losos.guest) name;
          in
          ''
            qemu-img convert -f raw -O qcow2 -c -o ${packed} \
              ${system.config.system.build.image}/${system.config.image.fileName} \
              $out/share/losos/machines/${name}.qcow2
            LOSOS_GUEST_APPLICATIONS=${system.config.system.path}/share/applications \
              bash ${guestRun} --list > $out/share/losos/machines/${name}.apps
          ''
        ) (lib.attrValues guests)
        +
          lib.concatMapStrings
            (
              {
                name,
                file,
                apps,
              }:
              ''
                qemu-img convert -f qcow2 -O qcow2 -c -o ${packed} ${file} \
                  $out/share/losos/machines/${name}.qcow2
                ${lib.optionalString (apps != null) ''
                  printf '%s\n' ${lib.escapeShellArg apps} > $out/share/losos/machines/${name}.apps
                ''}
              ''
            )
            (
              lib.mapAttrsToList (name: f: {
                inherit name;
                file = f.file;
                apps = f.apps;
              }) config.losos.machines.foreignTemplates
            )
      );

  # losos-guest-run as a build runs it, for the lists above: the user and
  # display are the guest's, and unused by --list.
  guestRun = pkgs.writeText "losos-guest-run" (
    builtins.replaceStrings [ "@user@" "@display@" ] [ "user" "wayland-0" ] (
      builtins.readFile ../guest/losos-guest-run.sh
    )
  );
in
{
  imports = [
    ./machines-options.nix
    ./machines-system.nix
  ];

  config = {
    # The LosOS guest, for a person's own apps.
    losos.machines.guests.losos-guest = ../guest;

    environment.systemPackages = [
      # Makes, lists, starts, stops and removes the machines.
      pkgs.losos-machine
      tools
    ]
    ++ lib.optional config.losos.machines.templates templates;
    environment.pathsToLink = [ "/share/losos/machines" ];

    # Buildable on their own whether or not the image carries them.
    system.build = {
      guestSystems = guests;
      machineTemplates = templates;
      machineTools = tools;
    };
  };
}
