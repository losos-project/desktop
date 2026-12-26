# What the pm tree's kernel layer did that nixpkgs leaves to the
# configuration. nixpkgs' common-config.nix already sets what systemd needs
# from the old kernel fragment, cgroups, BPF with BTF, seccomp, PSI and EFI
# among it, and builds the drivers that fragment listed as modules.
#
# Also where the image decides, on each machine, which of the drivers it
# carries that machine gets: nixos-facter reports the hardware early in every
# boot, and losos-hardware (src/losos-hardware) matches the report against
# `losos.hardware.rules` (docs/drivers.md).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  rules = pkgs.writeText "losos-hardware-rules.json" (
    builtins.toJSON {
      rules = lib.mapAttrsToList (name: rule: {
        inherit name;
        inherit (rule)
          classes
          vendor
          virtualisation
          load
          blacklist
          fallback
          flags
          reserve
          ;
        devices_file = if rule.devicesFile == null then null else toString rule.devicesFile;
        cpu_vendor = rule.cpuVendor;
      }) config.losos.hardware.rules;
    }
  );

  dir = "/run/losos/hardware";
in
{
  imports = [ ./hardware-options.nix ];

  config = {
    # zswap compresses pages in RAM before they reach losos-swap's encrypted
    # partition, which keeps a machine with little memory usable under load.
    # nixpkgs builds it into the kernel and leaves it off. The NixOS module sets
    # it on the command line and in sysfs, with zstd as the compressor.
    boot.zswap.enable = true;

    # GPU firmware from linux-firmware. amdgpu needs it to start any AMD GPU,
    # and nouveau needs NVIDIA's GSP firmware for Turing and newer. Without it
    # both fall back to llvmpipe. These are prebuilt vendor blobs, because no
    # source for them exists (docs/nixos.md, "What this trusts from outside").
    hardware.enableRedistributableFirmware = true;

    # Virtio and USB disks, missing from NixOS's default initrd list. The image
    # waits out every partition on them and drops to emergency mode without these.
    boot.initrd.availableKernelModules = [
      "virtio_pci"
      "virtio_blk"
      "virtio_scsi"
      "usb_storage"
      "uas"
    ];

    # NVIDIA cards older than Turing keep nouveau, with Mesa's NVK for Vulkan;
    # newer ones get NVIDIA's open module when nvidia.nix's rule matches.

    # The rules as the boot units read them, for `losos-hardware plan` by hand.
    environment.etc."losos/hardware-rules.json".source = rules;

    # Probe the hardware and write this boot's driver choices, before udev's
    # coldplug could load a driver a rule displaces and before
    # systemd-modules-load reads the ones it wants. That is every boot rather
    # than once at install: a card swapped in gets its driver on the boot it
    # first appears, and the probe is quick, since it reads PCI, USB and CPU
    # facts from sysfs and skips facter's slow items (monitors over DDC, disks)
    # and the udev database, which is not up yet. It needs nothing mounted
    # beyond what the initrd mounted.
    systemd.services.losos-hardware = {
      description = "Choose drivers for this machine's hardware";
      wantedBy = [ "sysinit.target" ];
      before = [
        "sysinit.target"
        "systemd-modules-load.service"
        "systemd-udev-trigger.service"
        "shutdown.target"
      ];
      conflicts = [ "shutdown.target" ];
      unitConfig.DefaultDependencies = false;
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        RuntimeDirectory = "losos/hardware";
        RuntimeDirectoryPreserve = true;
        ExecStart = [
          # `-`: if the probe fails, the plan is made from no report, which
          # matches nothing and still keeps every rule's reserved modules off.
          "-${lib.getExe pkgs.nixos-facter} --hardware pci,usb,cpu --output ${dir}/facter.json"
          "${lib.getExe pkgs.losos-hardware} plan --rules ${rules} --report ${dir}/facter.json"
        ];
      };
    };

    # When a rule's driver did not load, load its fallback, so a card NVIDIA's
    # module refuses still gets nouveau instead of no driver at all.
    # systemd-modules-load has returned by then, and a module it loaded has
    # bound its device.
    systemd.services.losos-hardware-fallback = {
      description = "Load fallback drivers for hardware whose chosen driver did not load";
      wantedBy = [ "sysinit.target" ];
      after = [
        "losos-hardware.service"
        "systemd-modules-load.service"
      ];
      before = [
        "sysinit.target"
        "shutdown.target"
      ];
      conflicts = [ "shutdown.target" ];
      unitConfig.DefaultDependencies = false;
      path = [ pkgs.kmod ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${lib.getExe pkgs.losos-hardware} fallback";
      };
    };

    # Services that only make sense on some hardware are in every image and
    # start only where facter found that hardware; the image cannot install
    # a package per machine, but it can leave one idle. Each rule sets a flag
    # its unit tests. A device plugged in after boot, such as a USB reader,
    # counts from the next boot, when the probe sees it.

    # fprintd with a reader libfprint drives, by the list NixOS's
    # hardware.facter module keeps of the IDs this nixpkgs' libfprint
    # supports. fprintd is started over D-Bus, by pam_fprintd and derisk's
    # reader prompt; without a reader that start is refused at once, and
    # both go on to the password.
    losos.hardware.rules.fingerprint = {
      # hwinfo files a reader under fingerprint when it knows the device, and
      # under usb or unknown when it does not.
      classes = [
        "fingerprint"
        "usb"
        "unknown"
      ];
      devicesFile = pkgs.runCommand "libfprint-devices.json" {
        nativeBuildInputs = [ pkgs.jq ];
      } "jq keys ${pkgs.path}/nixos/modules/hardware/facter/fingerprint/devices.json > $out";
      flags = [ "fingerprint" ];
    };
    systemd.services.fprintd.unitConfig.ConditionPathExists = "${dir}/flags/fingerprint";

    # thermald, which keeps an Intel CPU under its thermal limits by stepping
    # through gentler controls than the firmware's emergency throttling, so a
    # laptop runs cooler and quieter under load. It manages nothing on AMD or
    # in a VM.
    losos.hardware.rules.intel-thermald = {
      cpuVendor = "GenuineIntel";
      virtualisation = [ "none" ];
      flags = [ "intel-cpu" ];
    };
    services.thermald.enable = true;
    systemd.services.thermald.unitConfig.ConditionPathExists = "${dir}/flags/intel-cpu";
  };
}
