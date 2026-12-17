# Eval-only check of LosOS's layout on the desktop (storage.nix): two drives
# under a TPM2 token, and one drive with the key file in the initrd on a
# legacy BIOS; and the whole desktop with the switch on, which carries Nix
# and rebuilds itself (rebuild.nix) and boots by GRUB with boot assessment
# (grub.nix), while the image and the GSI do not. The
# check exists only if its assertions held; formatting a disk needs a VM.
{
  pkgs,
  common,
  self,
}:

let
  inherit (pkgs) lib;
  inherit (lib) assertMsg;

  evaluate =
    storage:
    (import "${pkgs.path}/nixos/lib/eval-config.nix" {
      system = null;
      modules = [
        common.nixosModules.disko
        common.nixosModules.impermanence
        ../modules/storage-options.nix
        ../modules/storage.nix
        {
          nixpkgs.hostPlatform = pkgs.stdenv.hostPlatform.system;
          # GRUB for UEFI, and for BIOS on the device disko names.
          boot.loader.grub = {
            efiSupport = true;
            efiInstallAsRemovable = true;
            devices = lib.mkOptionDefault [ "nodev" ];
          };
          system.stateVersion = "26.05";
          losos.storage = storage // {
            stateless = true;
          };
        }
      ];
    }).config;

  tpm = evaluate {
    drives = [
      "/dev/nvme0n1"
      "/dev/sda"
    ];
  };
  keyFile = evaluate {
    drives = [ "/dev/sda" ];
    tpm = false;
    bios = pkgs.stdenv.hostPlatform.isx86_64;
  };

  luks = c: c.boot.initrd.luks.devices.persist;
  parts = c: c.disko.devices.disk.drive0.content.partitions;
  failing = c: map (a: a.message) (lib.filter (a: !a.assertion) c.assertions);
  persisted = map (d: d.directory) tpm.environment.persistence."/persist".directories;

  arch = pkgs.stdenv.hostPlatform.parsed.cpu.name;
  image = self.nixosConfigurations."losos-desktop-${arch}";
  stateless =
    (image.extendModules {
      modules = [
        {
          losos.storage = {
            stateless = true;
            drives = [ "/dev/sda" ];
          };
        }
      ];
    }).config;
  # A legacy PC: GRUB's core goes to the first drive's MBR, beside UEFI's.
  biosGrub =
    (image.extendModules {
      modules = [
        {
          losos.storage = {
            stateless = true;
            drives = [ "/dev/sda" ];
            bios = true;
          };
        }
      ];
    }).config.boot.loader.grub.devices;
  upgrade = stateless.system.autoUpgrade;
  gate = stateless.losos.common.bootAssessment.healthGate;
  gsi = self.nixosConfigurations.losos-desktop-gsi-aarch64.config;
in
assert lib.all lib.id [
  (assertMsg (tpm.fileSystems."/".fsType == "tmpfs") "/ is not a tmpfs")
  (assertMsg (tpm.fileSystems."/persist".neededForBoot) "/persist is not needed for boot")
  (assertMsg (tpm.fileSystems."/boot".fsType == "vfat") "the ESP is not /boot")
  (assertMsg ((luks tpm).device == "/dev/persist-vg/persist") "/persist is not on the volume group")
  (assertMsg ((luks tpm).crypttabExtraOpts == [ "tpm2-device=auto" ]) "the TPM2 token is not used")
  (assertMsg (tpm.boot.initrd.secrets == { }) "the TPM2 path puts the key on the ESP")
  (assertMsg (tpm.disko.devices.disk.drive1.content.partitions ? pv) "the second drive is not pooled")
  (assertMsg ((parts tpm).swap.label == "losos-swap") "disk.nix's crypttab cannot find swap")
  (assertMsg ((parts tpm).ESP.size == "1G") "the ESP's size is lost")
  (assertMsg (lib.all (p: lib.elem p persisted) [
    "/nix"
    "/var"
    "/etc/nixos"
    "/home"
  ]) "a path the desktop needs is not persisted")
  (assertMsg ((luks keyFile).keyFile == "/crypto_keyfile.bin") "the key file does not open /persist")
  (assertMsg ((luks keyFile).crypttabExtraOpts == [ ]) "a key file and a TPM2 token are both used")
  (assertMsg (
    (parts keyFile) ? boot == keyFile.losos.storage.bios
  ) "the BIOS boot partition does not follow bios")
  (assertMsg (failing tpm == [ ]) "assertions fail: ${toString (failing tpm)}")
  (assertMsg (failing keyFile == [ ]) "assertions fail: ${toString (failing keyFile)}")
  (builtins.seq tpm.system.build.diskoScript.drvPath true)
  (assertMsg (stateless.nix.enable && stateless.system.switch.enable) "the desktop cannot rebuild")
  (assertMsg (
    upgrade.flake == "git+file:///etc/nixos#losos-desktop-${arch}"
  ) "the rebuild names another configuration")
  (assertMsg (lib.elem "--impure" upgrade.flags) "the rebuild cannot read install-target.nix")
  (assertMsg (!upgrade.allowReboot) "the desktop reboots under its person")
  (assertMsg stateless.nix.gc.automatic "old generations are never deleted")
  (assertMsg (!image.config.nix.enable && !image.config.system.switch.enable) "the image carries Nix")
  (assertMsg (!gsi.nix.enable) "the GSI carries Nix")
  (assertMsg (stateless.boot.loader.grub.enable && stateless.boot.loader.grub.efiSupport) "no GRUB")
  (assertMsg (stateless.boot.loader.grub.devices == [ "nodev" ]) "GRUB goes to an MBR on UEFI")
  (assertMsg (
    !pkgs.stdenv.hostPlatform.isx86_64 || biosGrub == [ "/dev/sda" ]
  ) "GRUB misses the BIOS boot partition")
  (assertMsg (stateless.boot.initrd.systemd.root == "fstab") "the tmpfs root is not mounted")
  (assertMsg (!stateless.boot.initrd.systemd.repart.enable) "the initrd repartitions disko's disk")
  (assertMsg (!stateless.systemd.services.losos-limine-menu.enable) "Limine's menu is written")
  (assertMsg (lib.elem "display-manager.service" gate.units) "the health gate skips the desktop")
  (assertMsg stateless.losos.common.bootAssessment.enable "new generations are not counted")
  (assertMsg (!image.config.boot.loader.grub.enable) "the image installs GRUB")
  (assertMsg (image.config.boot.initrd.systemd.root == "gpt-auto") "the image lost gpt-auto")
  (builtins.seq stateless.system.build.toplevel.drvPath true)
];
pkgs.runCommand "storage-layout" { } "touch $out"
