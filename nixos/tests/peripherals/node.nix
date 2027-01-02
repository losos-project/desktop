# The PC of the peripherals tests (../peripherals.nix, ../peripherals-online.nix):
# the OS's modules for its devices, a USB controller `pt` that nothing of the
# host's needs, and a person signed in.
{ pkgs, ... }:
{
  imports = [
    ../emulated-guests.nix
    ../../modules/network.nix
    ../../modules/adblock.nix
    ../../modules/hypervisor.nix
    ../../modules/service-machines.nix
    ../../modules/busybox-guests.nix
    ../../modules/busybox-host-kernel.nix
    ../../modules/passthrough.nix
    ../../modules/vm-call.nix
    ../../modules/network-machine.nix
    ../../modules/files-machine.nix
    ../../modules/peripherals.nix
  ];
  # The OS's overlay without its patched GTK and Qt, which nothing here
  # draws with (service-machines.nix does the same).
  nixpkgs.overlays = [
    (
      final: prev:
      removeAttrs (import ../../pkgs final prev) [
        "gtk3"
        "gtk4"
        "qt5"
        "qt6"
      ]
    )
  ];
  # The host keeps its network card: the network machine is
  # service-machines.nix's to test. The files machine is the one the
  # sticks go to.
  losos.machines.network.enable = false;
  losos.machines.files.enable = true;

  # The emulated IOMMU passthrough needs, and the controller on its own
  # in its group. And a longer look for work than emulated-guests.nix has:
  # the sound card's part took 463 seconds with it instead of 677 on Xeon
  # 8573C, where this test ran out of time, and is a little slower elsewhere.
  boot.kernelParams = [
    "haltpoll.guest_halt_poll_ns=1000000"
    "intel_iommu=on"
    "iommu=pt"
  ];
  virtualisation = {
    cores = 4;
    memorySize = 4096;
    qemu.options = [
      "-machine q35,kernel-irqchip=split"
      "-device intel-iommu,intremap=on,caching-mode=on"
      "-device qemu-xhci,id=pt,addr=0x0e"
      "-audiodev none,id=snd"
    ];
  };

  # The console a screenshot shows: which machines run, and where each
  # device went.
  environment.systemPackages = [
    (pkgs.writeShellScriptBin "losos-test-show" ''
      printf '\033c'
      echo
      ls /run/losos-machines
      ${pkgs.jq}/bin/jq -r '.[] | "\(.busid)  \(.name)  ->  \(.machine // "host")"' \
        /run/losos-peripherals/devices.json
      lsblk -o NAME,SIZE,TRAN
      echo
      su alice -c 'XDG_RUNTIME_DIR=/run/user/1000 pactl list sinks short' 2>/dev/null
      lpstat -v 2>/dev/null
      grep -H . /sys/devices/virtual/video4linux/*/name 2>/dev/null
    '')
    pkgs.pulseaudio
    # The camera, and what reads the host's.
    pkgs.python3
    pkgs.ffmpeg-headless
  ];
  # The image's monospace font (fonts.nix): CUPS prints text with it.
  fonts.packages = [ pkgs.nerd-fonts.hack ];
  # alice signed in at the first console, for a sound card's machine to
  # be played to, and bob with only programs running, in front of nothing.
  services.pipewire = {
    enable = true;
    pulse.enable = true;
  };
  users.users.alice = {
    isNormalUser = true;
    uid = 1000;
    # As the person at the seat reads a camera.
    extraGroups = [ "video" ];
  };
  users.users.bob = {
    isNormalUser = true;
    uid = 1001;
    linger = true;
  };
  services.getty = {
    autologinUser = "alice";
    autologinOnce = true;
  };
}
