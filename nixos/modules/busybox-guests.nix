# Service machines with no operating system of their own
# (docs/peripherals.md, "BusyBox machines"): BusyBox, the one program a machine is there
# to run, and the host's own kernel. The network, files, USB and Bluetooth
# machines, and the disposable machines devices are given, are each
# nothing but that, so there is no distribution in them to update, no
# service manager, no shell anyone logs in to, and nothing a compromised
# device driver could persist in: a machine's whole system is its initrd,
# in the host's verity /usr, and it starts over from it at every boot.
#
# Each losos.busyboxGuests.<name> builds `build.kernel`, `build.initrd`
# and `build.cmdline`, which service-machines.nix boots directly
# (QEMU's -kernel, -initrd and -append). The kernel is the host's,
# the file the host booted, so a guest runs whatever kernel the host
# runs and an update moves both; the initrd holds BusyBox, the closure of
# the machine's packages (a dynamically linked program brings its glibc,
# not a NixOS), the host kernel's modules the machine names with what they
# depend on, and /init, which mounts the kernel's filesystems, loads those
# modules, mounts the machine's 9p shares, runs /etc/init.d/* and then
# replaces itself with the machine's program, which is PID 1 from then on.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # The image with every module's certificate in it (kernel-hardening.nix),
  # since the plain build trusts none and a machine's /init would load no
  # module from the host's tree. The plain build only where nothing makes
  # that image.
  kernelFile =
    config.system.build.kernelImage
      or "${config.boot.kernelPackages.kernel}/${config.system.boot.loader.kernelFile}";

  # The console QEMU's machine type has as its first serial port.
  console = "ttyS0";

  # Kicksecure's hardening, the same data the NixOS service machines take
  # through kicksecure.nix: a BusyBox machine has no sysctl.d, so /init sets
  # the sysctls, and its modprobe reads the modules from a modprobe.d file.
  kicksecure = import ../guest/kicksecure-settings.nix {
    # The guest's own BusyBox false, which core dumps are piped to.
    falseProgram = "/bin/false";
  };

  # Only root, which every machine's program runs as. OpenSSH's sftp-server
  # and D-Bus stop when their user has no name.
  accounts = {
    "/etc/passwd" = pkgs.writeText "passwd" "root:x:0:0:root:/:/bin/sh\n";
    "/etc/group" = pkgs.writeText "group" "root:x:0:\n";
  };

  guest =
    { name, config, ... }:
    {
      imports = [
        ./busybox-guest-options.nix
        (import ./busybox-power-button.nix { inherit pkgs; })
      ];

      config.build =
        let
          hardened = config.kicksecure.enable;
          allowed = config.kicksecure.allowModules;
          # `install <module> false` stops a module even when it is asked
          # for by name, as security-misc does it; a blacklisted one only
          # never loads by its device's alias, which is how mdev asks.
          modprobeConf = pkgs.writeText "losos-guest-${name}-kicksecure.conf" (
            lib.concatMapStrings (m: "install ${m} /bin/false\n") (
              lib.subtractLists allowed (lib.flatten (lib.attrValues kicksecure.disabledModules))
            )
            + lib.concatMapStrings (m: "blacklist ${m}\n") (
              lib.subtractLists allowed kicksecure.blacklistedModules
            )
          );
          sysctl = kicksecure.sysctl // config.kicksecure.sysctl;
          files =
            accounts
            // config.files
            // lib.optionalAttrs hardened { "/etc/modprobe.d/kicksecure.conf" = modprobeConf; };

          modules = pkgs.makeModulesClosure {
            kernel = config'.system.modulesTree;
            firmware = config'.hardware.firmware;
            rootModules = [
              # The bus every one of QEMU's virtio devices is on.
              "virtio_pci"
              "vmw_vsock_virtio_transport"
              "9p"
              "9pnet_virtio"
            ]
            ++ lib.optionals (!config.fromHostStore) config.modules;
            # A module this kernel builds in rather than as a module.
            allowMissing = true;
          };

          # BusyBox under everything: kmod's modprobe, which reads the
          # kernel's compressed modules, and a machine's own programs win
          # where both have one.
          path = pkgs.buildEnv {
            name = "losos-guest-${name}-path";
            paths = [ (lib.lowPrio pkgs.busybox) ] ++ map lib.hiPrio ([ pkgs.kmod ] ++ config.packages);
            pathsToLink = [ "/bin" ];
          };

          # mdev loads a hotplugged device's driver by its modalias.
          mdevConf = pkgs.writeText "mdev.conf" ''
            $MODALIAS=.* 0:0 0660 @modprobe -b -q "$MODALIAS"
          '';

          # Static, for a machine that runs from the host's store.
          busybox = pkgs.pkgsStatic.busybox;
          # these without its initrd holding them, so the host's closure
          # must.
          hostPaths = [
            path
            mdevConf
            config'.system.modulesTree
            # /init's PATH while it makes the links below: once the host's
            # store is mounted over the initrd's, its applets are the
            # host's too, and a host whose closure lacks them ("mkdir: not
            # found", every link missing) leaves the machine without its
            # configuration.
            busybox
          ]
          ++ lib.attrValues files;

          init = import ./busybox-guest-init.nix {
            inherit
              lib
              pkgs
              name
              config
              modules
              path
              files
              mdevConf
              busybox
              hardened
              sysctl
              ;
            hostModules = config'.system.modulesTree;
          };
        in
        {
          # /init on its own, to read what a machine starts with without
          # building its initrd.
          inherit init;
          kernel = kernelFile;
          initrd = import ./busybox-guest-initrd.nix {
            inherit
              lib
              pkgs
              name
              config
              init
              modules
              path
              files
              mdevConf
              busybox
              ;
          };
          hostPaths = lib.optionals config.fromHostStore hostPaths;
          cmdline = lib.concatStringsSep " " (
            [
              "console=${console}"
              "rdinit=/init"
              # A machine that cannot go on stops rather than waits.
              "panic=-1"
              "loglevel=4"
            ]
            ++ lib.optional (config.firmwarePath != null) "firmware_class.path=${config.firmwarePath}"
            # The kernel takes what it knows; what it does not reaches
            # /init as arguments and variables, which it ignores.
            ++ lib.optionals hardened kicksecure.kernelParams
          );
        };
    };

  # The host's configuration, under the submodule's own `config`.
  config' = config;
in
{
  config.system.extraDependencies = lib.concatMap (guest: guest.build.hostPaths) (
    lib.attrValues config.losos.busyboxGuests
  );

  options.losos.busyboxGuests = lib.mkOption {
    type = lib.types.attrsOf (lib.types.submodule guest);
    default = { };
    description = ''
      Machines that are BusyBox, one program and the host's kernel, by
      name. Each gives `build.kernel`, `build.initrd` and `build.cmdline`.
    '';
  };
}
