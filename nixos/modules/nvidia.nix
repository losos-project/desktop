# NVIDIA's driver, for the machines whose card it supports.
#
# The image is one build for every PC, so this does what NixOS's own
# hardware.nvidia module does, minus the two things that module assumes about
# the machine: it blacklists nouveau and loads nvidia_uvm at every boot, which
# would leave a machine with an older NVIDIA card without a driver and fail
# systemd-modules-load on every machine with none. Here both drivers are in
# the image, and the rule at the bottom decides at boot from nixos-facter's
# report: a card the driver supports goes to NVIDIA's open kernel module, and
# everywhere else NVIDIA's modules are kept off and nouveau keeps every card
# (hardware.nix, docs/drivers.md).
#
# The open module, not the closed one: NVIDIA's current branch supports only
# Turing (GTX 16xx, RTX 20xx) and newer, all of which the open module drives,
# and it is the module NVIDIA develops. Maxwell, Pascal and Volta cards are in
# NVIDIA's 580 legacy branch, so they stay on nouveau, with Mesa's NVK for
# Vulkan.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  base = config.boot.kernelPackages.nvidiaPackages.production;

  vramDir = "/run/nvidia-suspend";

  packages = import ./nvidia-packages.nix { inherit pkgs base; };
  inherit (packages) nvidia supportedGpus eglPlatforms;
in
{
  # The kernel refuses a module without a signature it can check
  # (kernel-hardening.nix). nixpkgs' nvidia-open signs its modules as it
  # builds them, each with a certificate of its own, and the kernel image
  # this OS boots carries every installed module's certificate, so NVIDIA's
  # loads like the kernel's own.
  imports = [ ./kernel-hardening.nix ];

  # The only unfree package in the image. NVIDIA's licence lets it be
  # redistributed unmodified, which is what the image and the binary cache do
  # (docs/trust.md); the open kernel module is MIT/GPL and not covered.
  nixpkgs.config.allowUnfreePredicate =
    pkg:
    builtins.elem (lib.getName pkg) [
      "nvidia-x11"
    ];

  # NVIDIA's open module, for the same driver version as the userspace below.
  #
  # It used to be compiled inside the kernel's own build, when the kernel
  # signed its modules with a key it generated and threw away, so nothing
  # built afterwards could be signed. nixpkgs' kernel signs with kmodigest
  # now, which any module build can run, so the module is nixpkgs' package
  # again.
  boot.extraModulePackages = [ base.open ];

  boot.extraModprobeConfig = ''
    # KMS, and a framebuffer console on it, which the compositor's GBM scanout
    # needs. The driver defaults to both since 570; set for clarity.
    options nvidia_drm modeset=1 fbdev=1
    # Suspend through the kernel's own notifiers (open module,
    # 595 and later) instead of nvidia-sleep.sh units around
    # systemd-suspend.service, keeping video memory across them in a file in
    # the tmpfs below. The rules below make the device files: NVIDIA's
    # libraries would else try to put right the owner they see in a container.
    options nvidia NVreg_ModifyDeviceFiles=0 NVreg_UseKernelSuspendNotifiers=1 NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=${vramDir}
  '';

  # Where the driver saves video memory over a suspend: the session's
  # framebuffers and textures. Not /tmp or /var/tmp, which are on the root
  # partition, unencrypted ext4 (docs/layout.md): this tmpfs keeps them in
  # RAM, which suspend keeps powered. Its size is a ceiling,
  # not a reservation, and as large as memory, since the copy has to fit
  # all of the card's used memory; tmpfs pages can go to that swap too.
  # Mounted only on machines the NVIDIA rule matched.
  systemd.mounts = [
    {
      what = "tmpfs";
      where = vramDir;
      type = "tmpfs";
      options = "mode=0700,size=100%";
      wantedBy = [ "sysinit.target" ];
      before = [ "systemd-modules-load.service" ];
      after = [ "losos-hardware.service" ];
      unitConfig = {
        DefaultDependencies = false;
        ConditionPathExists = "/run/losos/hardware/flags/nvidia";
      };
    }
  ];

  # GSP firmware: the open module runs the GPU's resource manager on the
  # card's GSP, from this firmware. It is NVIDIA's build for this driver
  # version; nouveau's copy in linux-firmware is a different, older one.
  hardware.firmware = [ nvidia.firmware ];

  hardware.graphics.extraPackages = [
    nvidia.out
    eglPlatforms
    # VA-API through NVDEC, so browsers and GStreamer decode video on the
    # card. libva picks it by the DRM driver's name, so it stays idle on
    # every other GPU.
    pkgs.nvidia-vaapi-driver
  ];

  # libglvnd's EGL looks for external platforms here, not in
  # /run/opengl-driver, where hardware.graphics puts them.
  environment.etc."egl/egl_external_platform.d".source =
    "/run/opengl-driver/share/egl/egl_external_platform.d/";

  # nvidia-smi, which is the first thing anyone asks for when the card
  # misbehaves.
  environment.systemPackages = [ nvidia.bin ];

  services.udev.extraRules = ''
    # The device nodes CUDA, Vulkan and EGL open, which nvidia-modprobe makes
    # elsewhere; NixOS's module makes them the same way.
    KERNEL=="nvidia", RUN+="${pkgs.runtimeShell} -c 'mknod -m 666 /dev/nvidiactl c 195 255'"
    KERNEL=="nvidia", RUN+="${pkgs.runtimeShell} -c 'for i in $$(cat /proc/driver/nvidia/gpus/*/information | grep Minor | cut -d \  -f 4); do mknod -m 666 /dev/nvidia$${i} c 195 $${i}; done'"
    KERNEL=="nvidia_modeset", RUN+="${pkgs.runtimeShell} -c 'mknod -m 666 /dev/nvidia-modeset c 195 254'"
    KERNEL=="nvidia_uvm", RUN+="${pkgs.runtimeShell} -c 'mknod -m 666 /dev/nvidia-uvm c $$(grep nvidia-uvm /proc/devices | cut -d \  -f 1) 0'"
    KERNEL=="nvidia_uvm", RUN+="${pkgs.runtimeShell} -c 'mknod -m 666 /dev/nvidia-uvm-tools c $$(grep nvidia-uvm /proc/devices | cut -d \  -f 1) 1'"
    # Let a laptop's NVIDIA GPU power down while nothing uses it. The driver
    # does runtime power management on Turing and newer, but the kernel only
    # suspends a PCI device whose power/control says auto.
    ACTION=="bind", SUBSYSTEM=="pci", ATTR{vendor}=="0x10de", ATTR{class}=="0x030000", TEST=="power/control", ATTR{power/control}="auto"
    ACTION=="bind", SUBSYSTEM=="pci", ATTR{vendor}=="0x10de", ATTR{class}=="0x030200", TEST=="power/control", ATTR{power/control}="auto"
  '';

  losos.hardware.rules.nvidia-open = {
    classes = [ "graphics_card" ];
    vendor = 4318; # 0x10de, NVIDIA
    devicesFile = supportedGpus;
    load = [
      "nvidia"
      "nvidia_modeset"
      "nvidia_drm"
      "nvidia_uvm"
    ];
    # nova_core is the kernel's own Rust driver for the same GPUs. nixpkgs
    # builds it off today; NixOS's NVIDIA module blacklists it as well, for
    # when that changes.
    blacklist = [
      "nouveau"
      "nova_core"
    ];
    # If NVIDIA's module refuses the card, nouveau still drives it.
    fallback = [ "nouveau" ];
    flags = [ "nvidia" ];
    # Their aliases claim every NVIDIA display controller, older ones too, so
    # on every machine the rule does not match, udev must not load them.
    reserve = [
      "nvidia"
      "nvidia_drm"
      "nvidia_modeset"
      "nvidia_uvm"
    ];
  };
}
