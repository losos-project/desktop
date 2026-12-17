# The kernel's own defences, on by default: module signatures, the IOMMU and
# BPF JIT hardening, with lockdown as an option (docs/kernel-hardening.md).
# losos-security reports each of them (docs/security-report.md). They are
# set through losos-project/common's hardening module.
#
# The sysctls apply wherever this OS runs, a phone's vendor kernel included.
# Lockdown and the IOMMU's command line are for the kernel the PC image
# boots; a Halium build carries no kernel (halium/boot.nix).
{ config, lib, ... }:

let
  pc = config.boot.kernel.enable;

  inherit (config.system.boot.loader) kernelFile;

  # The kernel image with the certificate of every module the system
  # installs, the kernel's own and nvidia.nix's, from the same tree modprobe
  # loads them from.
  kernelImage = config.boot.kernelPackages.rebuildImage {
    target = kernelFile;
    inherit (config.system) modulesTree;
  };
in
{
  options.losos.kernel.lockdown = lib.mkOption {
    type = lib.types.enum [
      "none"
      "integrity"
      "confidentiality"
    ];
    default = "none";
    description = ''
      The kernel's lockdown mode on the PC image's command line. `none`, the
      default, lets root write MSRs, which CPU undervolting on battery needs
      (docs/battery.md); module signatures are enforced either way.
      `integrity` is the mode this OS booted in before that, and
      `confidentiality` also stops root reading kernel memory. A machine
      with UEFI Secure Boot on may still be locked down by its firmware's
      own request, whatever this says.
    '';
  };

  # The settings themselves are losos-project/common's hardening module
  # (flake.nix imports it beside these modules); this says which of them
  # this OS takes.
  config.losos.common.hardening = {
    enable = true;

    # The sysctls apply wherever this OS runs, a phone's vendor kernel
    # included; the command line only where the image carries the kernel.
    commandLine.enable = pc;

    # BPF loads programs into the kernel and compiles them to machine code,
    # so it has been a steady source of privilege escalation. nixpkgs'
    # kernel already starts with unprivileged BPF off (BPF_UNPRIV_DEFAULT_OFF),
    # as 2, which root may turn back on; 1 is the setting nothing can undo
    # until the next boot, and every BPF user in the image (systemd's cgroup
    # filters, libvirt) runs as root. bpf_jit_harden 2 blinds the constants
    # in every JIT-compiled program, root's included, against JIT spraying;
    # 1 would spare root's programs, which cost too little to compile to be
    # worth sparing.
    bpf = true;

    # nixpkgs' kernel has the lockdown LSM and module signatures but
    # enforces neither, so both are asked for on the kernel's command line.
    # That leaves the kernel nixpkgs' own, from cache.nixos.org; what this
    # project builds is only the second link of it with the module
    # certificates in it, below. nixpkgs signs every module with kmodigest,
    # which makes each one a certificate of its own from the module's
    # contents, so a module package built later is signed the same way
    # (nvidia.nix). sig_enforce is an enable-only switch: once on, nothing
    # turns it off, and losos-security reads it from
    # /sys/module/module/parameters/sig_enforce.
    moduleSignatures.enforce = true;

    # Lockdown keeps root from changing the running kernel: no /dev/mem, no
    # unsigned kexec, no raw PCI or MSR writes. Off by default, because
    # saving power on battery means undervolting the CPU, a raw MSR write
    # (power.nix, docs/battery.md). The command line is built into the UKI,
    # and Limine chainloads the UKI without arguments (docs/secure-boot.md).
    # Locked down, the kernel refuses to hibernate, which is why
    # hibernate.nix is gone (docs/hibernation.md).
    inherit (config.losos.kernel) lockdown;

    # Strict IOMMU translation and, on x86, Intel's IOMMU switched on;
    # without it a Thunderbolt or PCIe device can read all of memory. Not
    # efi=disable_early_pci_dma: the kernel's help warns that it breaks some
    # machines, and the image boots on hardware nobody tested
    # (docs/kernel-hardening.md, Not done).
    iommu.enable = true;

    # The rest of the common baseline is not taken: the KSPP command line
    # and sysctls, its module block list, kexec and hibernation protection,
    # forced page table isolation and the network sysctls. The image has not
    # been tried on hardware with them.
    commandLine = {
      memory = false;
      disableDebugfs = false;
      cpuMitigations = false;
    };
    kernelImage = {
      protect = false;
      pageTableIsolation = false;
    };
    sysctls = false;
    network.enable = false;
    modules.blocked = [ ];
  };

  # The kernel image as linked carries no module certificates: nixpkgs
  # leaves room for them and puts them in only when asked. Without them
  # this kernel would load no module at all, its own included. This is a
  # second link of nixpkgs' own kernel, not a build of it.
  config.boot.uki.settings.UKI.Linux = lib.mkIf pc "${kernelImage}/${kernelFile}";

  # The same image for what boots this kernel without the UKI: the system's
  # own kernel link, which QEMU boots in the VM tests (NixOS links the plain
  # build first), and service machines (service-machines.nix).
  config.system.build.kernelImage = lib.mkIf pc "${kernelImage}/${kernelFile}";

  config.system.systemBuilderCommands = lib.mkIf pc (
    lib.mkAfter ''
      ln -sf ${kernelImage}/${kernelFile} $out/kernel
    ''
  );
}
