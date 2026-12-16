# Eval-only check of LosOS's layout on the desktop (storage.nix): two drives
# under a TPM2 token, and one drive with the key file in the initrd on a
# legacy BIOS. The check exists only if its assertions held; formatting a
# disk needs a VM.
{
  pkgs,
  common,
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
];
pkgs.runCommand "storage-layout" { } "touch $out"
