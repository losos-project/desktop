# The kernel's own defences, on by default: lockdown, the IOMMU and BPF JIT
# hardening (docs/kernel-hardening.md). losos-security reports each of them
# (docs/security-report.md), and without this module all three failed on
# every machine.
#
# The sysctls apply wherever this OS runs, a phone's vendor kernel included.
# Lockdown and the IOMMU's command line are for the kernel the PC image
# boots; a Halium build carries no kernel (halium/boot.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (pkgs.stdenv.hostPlatform) isx86;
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

  config.boot = {
    # BPF loads programs into the kernel and compiles them to machine code, so
    # it has been a steady source of privilege escalation. nixpkgs' kernel
    # already starts with unprivileged BPF off (BPF_UNPRIV_DEFAULT_OFF), as 2,
    # which root may turn back on. 1 is the setting nothing can undo until the
    # next boot; every BPF user in the image (systemd's cgroup filters,
    # libvirt) runs as root.
    kernel.sysctl."kernel.unprivileged_bpf_disabled" = 1;

    # 2 blinds the constants in every JIT-compiled program, root's included,
    # so a program cannot smuggle chosen machine code into executable kernel
    # memory (JIT spraying). 1 would spare root's programs, which are the ones
    # systemd loads, and those cost too little to compile to be worth sparing.
    kernel.sysctl."net.core.bpf_jit_harden" = 2;

    # The kernel image as linked carries no module certificates: nixpkgs
    # leaves room for them and puts them in only when asked. Without them
    # this kernel would load no module at all, its own included. This is a
    # second link of nixpkgs' own kernel, not a build of it.
    uki.settings.UKI.Linux = lib.mkIf pc "${kernelImage}/${kernelFile}";

    # nixpkgs' kernel has the lockdown LSM and module signatures but enforces
    # neither, so module signing is asked for here, and lockdown too where
    # `losos.kernel.lockdown` says so, on the kernel's command line. That
    # leaves the kernel nixpkgs' own, from cache.nixos.org, and every module
    # package built against it with it; what this project builds is only the
    # second link of that kernel with the module certificates in it, below.
    #
    # Lockdown keeps root from changing the running kernel: no /dev/mem, no
    # unsigned kexec, no raw PCI or MSR writes, and no unsigned modules. The
    # last of those is what module.sig_enforce=1 does by itself, so a
    # machine that runs with lockdown off still loads only signed modules.
    # nixpkgs signs every module with kmodigest, which makes each one a
    # certificate of its own from the module's contents, so a build is the
    # same each time and a module package built later is signed the same way
    # (nvidia.nix). The kernel trusts those certificates only once they are
    # in its image, which is what the image below is for.
    #
    # lockdown= is an early parameter, so the kernel locks down before
    # anything runs on its way up. Nothing can lower it afterwards: writing
    # /sys/kernel/security/lockdown can only raise the mode, and the
    # parameter itself takes integrity or confidentiality and nothing else.
    # The command line is built into the UKI, and Limine chainloads the UKI
    # without arguments (docs/secure-boot.md), so nothing between power and
    # boot can put another one in its place. sig_enforce is an enable-only
    # switch: once on, nothing turns it off.
    #
    # Off by default, because saving power on battery means undervolting the
    # CPU, which is a raw MSR write (power.nix, docs/battery.md). Integrity
    # rather than confidentiality when it is on, which would also stop root
    # reading kernel memory through perf, kprobes, tracefs and BPF and so
    # take profilers and tracing away (docs/kernel-hardening.md).
    #
    # Locked down, the kernel refuses to hibernate, however well the image
    # is protected, which is why hibernate.nix is gone (docs/hibernation.md).
    kernelParams = lib.mkIf pc (
      [
        # Lockdown refuses an unsigned module when it is on; this makes the
        # kernel refuse one either way, and
        # /sys/module/module/parameters/sig_enforce say so, which is what
        # losos-security reads.
        "module.sig_enforce=1"

        # Translate every device's DMA through the IOMMU rather than letting a
        # driver ask for an identity mapping. That is already the build's
        # default; saying it keeps a future default from turning it off.
        "iommu.passthrough=0"
        # Invalidate the IOMMU's cache when a driver unmaps a buffer, not in a
        # later batch. In lazy mode a device can still reach a buffer the
        # kernel has freed and reused, which is a window a malicious
        # peripheral can aim for. It costs throughput only on links far faster
        # than a desktop's.
        "iommu.strict=1"
      ]
      # AMD's IOMMU is on whenever the firmware describes one. Intel's is off
      # unless asked for (INTEL_IOMMU_DEFAULT_ON is unset in nixpkgs), and
      # without it a Thunderbolt or PCIe device can read all of memory.
      ++ lib.optional isx86 "intel_iommu=on"
      ++ lib.optional (config.losos.kernel.lockdown != "none") "lockdown=${config.losos.kernel.lockdown}"
    );
  };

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
