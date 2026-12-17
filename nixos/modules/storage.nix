# LosOS's layout on the desktop (losos.storage.stateless), through
# losos-project/common: disko lays the drives out, impermanence brings back
# what is listed here from /persist onto a tmpfs root.
#
# /persist is LUKS2 ext4 on LVM over every drive, formatted from the random
# hex key file the installer writes to /etc/keys/persist-keyfile, and opened
# by a TPM2 token or, without a TPM, by that file in the initrd. homed's
# per-person LUKS homes live on the persisted /home, inside it.
{ config, lib, ... }:

let
  cfg = config.losos.storage;
in
{
  config = lib.mkIf cfg.stateless {
    assertions = [
      {
        assertion = cfg.drives != [ ];
        message = "losos.storage.drives must list at least one drive.";
      }
      {
        assertion = cfg.bios -> config.nixpkgs.hostPlatform.isx86_64;
        message = "losos.storage.bios: only an x86_64 PC starts by legacy BIOS.";
      }
    ];

    losos.common.disko = {
      enable = true;
      disks = cfg.drives;
      biosBoot = cfg.bios;
      esp.size = cfg.espSize;
      # disk.nix's crypttab line finds it by this name and keys it from
      # /dev/urandom at every boot.
      swap = {
        enable = true;
        size = cfg.swapSize;
        label = "losos-swap";
      };
      persist = {
        pool = "lvm";
        inherit (cfg) fillPercent;
        encryption = {
          enable = true;
          passwordFile = "/etc/keys/persist-keyfile";
          unlock = if cfg.tpm then "tpm2" else "keyFile";
        };
      };
    };

    losos.common.impermanence = {
      enable = true;
      directories = [
        # The store and the system's state: every service's /var/lib,
        # homed's identities among them, and the logs.
        "/nix"
        "/var"
        # The flake the machine rebuilds from, with its install-target.nix.
        "/etc/nixos"
        # The key /persist was formatted with: the recovery slot.
        {
          directory = "/etc/keys";
          mode = "0700";
        }
        {
          directory = "/etc/credstore.encrypted";
          mode = "0700";
        }
        {
          directory = "/etc/NetworkManager/system-connections";
          mode = "0700";
        }
        # homed's encrypted home images, one per person.
        "/home"
      ];
      files = [ "/etc/machine-id" ];
    };
  };
}
