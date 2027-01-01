# What schizo mode (schizo.nix) adds to the kernel's command line, on top of
# what every start has (docs/schizo-mode.md, "The kernel").
#
# A kernel takes these only as it starts, and the command line is inside the
# signed UKI. So each UKI carries a second command line (uki.nix), and
# Limine's menu starts that one while schizo mode is on (limine-menu.sh).
{ config, lib, ... }:

let
  kicksecure = import ../guest/kicksecure-settings.nix { falseProgram = ""; };
in
{
  options.losos.schizo.kernelParams = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    description = ''
      Kernel parameters for a start with schizo mode on, added to
      `boot.kernelParams`. A PC that does not start with them still has the
      "(standard kernel settings)" entry in the boot menu.
    '';
  };

  config.losos.schizo.kernelParams =
    # Less what every start has already.
    lib.subtractLists config.boot.kernelParams kicksecure.hostKernelParams ++ [
      # The firmware drops its own IOMMU setup as it hands over to the kernel.
      # Until the kernel has made its own, no device behind a PCI bridge may
      # use DMA. The kernel's help warns that some PCs do not start with it.
      "efi=disable_early_pci_dma"
      # Not even root may read the kernel's memory or change the kernel. CPU
      # undervolting on an Intel CPU is refused with it (docs/battery.md).
      "lockdown=confidentiality"
    ];
}
