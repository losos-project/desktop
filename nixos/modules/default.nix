# LosOS Desktop as a NixOS module, for x86_64 PCs. Importing
# this is the whole OS; a host configuration adds nothing but its version (see flake.nix).
#
# docs/nixos.md maps each file here to the piece of the pm tree it replaces.
{
  imports = [
    ./base.nix
    ./boot.nix
    ./login-health.nix
    ./limine.nix
    ./limine-release.nix
    ./uki.nix
    ./uki-sbat.nix
    ./uki-files.nix
    ./secure-boot.nix
    ./bios.nix
    ./splash.nix
    ./boot-sound.nix
    ./hardware.nix
    ./udev-rules.nix
    ./nvidia.nix
    ./system-control.nix
    ./admin-call.nix
    ./adblock-own.nix
    ./hypervisor.nix
    ./machine-windows.nix
    ./machine-labels.nix
    ./machines.nix
    ./service-machines.nix
    ./schizo-indicator.nix
    ./schizo.nix
    ./schizo-reboot.nix
    ./busybox-guests.nix
    ./busybox-host-kernel.nix
    ./passthrough.nix
    ./gaming.nix
    ./hidden-apps.nix
    ./vm-call.nix
    ./network-machine.nix
    ./edge-exit.nix
    ./vpn.nix
    ./files-machine.nix
    ./shares-machine.nix
    ./peripherals.nix
    ./portal-backend.nix
    ./portal-machine.nix
    ./stay-awake.nix
    ./windows-apps.nix
    ./windows-card.nix
    ./apple-systems.nix
    ./linux-systems.nix
    ./guest-sleep.nix
    ./macos-apps.nix
    ./android-apps.nix
    ./packages.nix
    ./router.nix
    ./handbook.nix
    ./terminal-container.nix
    ./catalogues.nix
    ./flatpak-apps.nix
    ./flatpak-losos.nix
    ./derisk-from-flatpak.nix
    ./derisk-files.nix
    ./flatpak-app-results.nix
    ./games-machine.nix
    ./danube-machine.nix
    # Security keys and smart card readers, lent to the machines.
    ./tokens.nix
    # Signing in with the Slovak eID card, through the eID machine.
    ./eid-signin.nix
    ./allocator.nix
    ./no-jit.nix
    ./flathub-seed.nix
    ./image.nix
    ./bin-sh.nix
    ./glibc-fixes.nix
    ./release-artifacts.nix
    ./uki-files.nix
    ./disk.nix
    ./swap.nix
    ./home-disks.nix
    ./emergency.nix
    # LosOS's layout through losos-project/common, while the switch is off
    # (losos.storage.stateless).
    ./storage-options.nix
    ./storage.nix
    ./grub.nix
    ./rebuild.nix
    ./install-target.nix
    ./installer-stateless.nix
    # hibernate.nix is gone: the kernel is locked down (kernel-hardening.nix),
    # and a locked-down kernel refuses to hibernate. It sealed the swap's key
    # to the TPM so a laptop could write its memory there and resume from it
    # (docs/hibernation.md).
    ./update.nix
    ./update-confirmed.nix
    ./update-source.nix
    ./release-key.nix
    ./release-attestation.nix
    ./installer.nix
    ./windows-installer.nix
    ./agent.nix
    # testing.nix is gone: its losos-selftest unit sat in every boot's
    # transaction and sometimes kept losos-limine-bless from running, and its
    # losos-ota-test could install an unverified release. Tests wait for the
    # bless themselves and rewrite sysupdate's transfers from the driver.
  ];
}
