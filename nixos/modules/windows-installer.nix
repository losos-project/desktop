# The installer for a machine that runs Windows: a Windows program that
# shrinks C: and installs LosOS in the space beside it (docs/windows-installer.md).
#
# Like installer.nix, this is the OS's half: the program is built from this
# configuration's own channel URL, release key, image id, /usr slot size, and
# the Limine limine.nix puts on an ESP, so it installs exactly what
# an update of this OS would fetch, into a slot of the size first boot
# expects. A release carries it beside the ISO (release-artifacts.nix).
#
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  # The OS updating through losos-update-source on 127.0.0.1, which a
  # Windows machine does not run: the program then reads the same index of
  # GitHub Releases that service does.
  local = config.services.losos-update-source.index != null;
  inherit (config.image.repart.verityStore) partitionIds;
  espContents = config.image.repart.partitions.${partitionIds.esp}.contents;
in
{
  system.build.windowsInstaller =
    pkgs.pkgsCross.mingw-msvcrt-x86_64.callPackage ../pkgs/losos-windows-installer.nix
      {
        updateUrl = if local then null else cfg.update.baseUrl;
        updateIndex = if local then config.services.losos-update-source.defaultIndex else null;
        inherit (cfg.update) pubring;
        # One PEM file holding every key a release may be signed with.
        releaseKeys =
          if cfg.update.releaseKeys == [ ] then
            null
          else
            pkgs.concatText "release-keys.pem" cfg.update.releaseKeys;
        # What GitHub's attestation is checked against, where the OS checks it.
        attestation =
          if config.services.losos-update-source.releaseAttested == null then
            null
          else
            pkgs.writeText "release-attestation.json" (
              builtins.toJSON {
                inherit (cfg.release.attestation)
                  addresses
                  signer
                  kind
                  manifest
                  ;
                repository = cfg.release.attestation.repositoryId;
                roots = builtins.readFile cfg.release.attestation.roots;
                certificates = builtins.readFile cfg.release.attestation.certificates;
              }
            );
        imageId = config.system.image.id;
        arch = cfg.arch.name;
        inherit (cfg) usrSize;
        loader = espContents."/EFI/losos/grub${cfg.arch.efi}.efi".source;
      };
}
