# PureDarwin for macOS app support (docs/macos-apps.md#puredarwin): a free
# system built from Apple's open-source Darwin, with frameworks of its own
# that run some Mac apps. Apple's licence has no say in where it runs, so it
# is what a PC that is not a Mac is offered first.
#
# One release is named here with its checksum. Each person downloads it from
# PureDarwin's own releases the first time and keeps a disk of their own.
# `puredarwin` (puredarwin.sh) makes that disk, has puredarwin-predeploy.nix
# add to it, and runs it in QEMU. Its apps' windows come over vsock and open
# through waypipe (puredarwin-apps.nix); remote-viewer shows its own screen.
{
  writeShellApplication,
  coreutils,
  curl,
  e2fsprogs,
  gawk,
  libnotify,
  losos-draws-with-card,
  losos-guest-sleep,
  passt,
  puredarwin-apps,
  puredarwin-predeploy,
  qemu_kvm,
  socat,
  systemd,
  util-linux,
  vhost-device-vsock,
  virt-viewer,
  vulkan-loader,
  zstd,
}:

let
  version = "2026.12.1";
  image = "puredarwin-wayland-${version}.20261218.1115.111aea1-x86_64.img.zst";
in
writeShellApplication {
  name = "puredarwin";
  runtimeInputs = [
    coreutils
    curl
    e2fsprogs
    gawk
    libnotify
    losos-draws-with-card
    losos-guest-sleep
    # Its network, which QEMU starts by name.
    passt
    puredarwin-apps
    puredarwin-predeploy
    # The QEMU every machine runs in, already in the image.
    qemu_kvm
    socat
    systemd
    util-linux
    vhost-device-vsock
    virt-viewer
    zstd
  ];
  text = ''
    url=https://github.com/PureDarwin/PureDarwin/releases/download/v${version}/${image}
    sha256=f5fa46c6b9d020dc620112a17ca6a8884155ef7126f69f01c43343f9d4d598a7
    firmware=${qemu_kvm}/share/qemu
    vulkan=${vulkan-loader}/lib
    addition=${puredarwin-predeploy}
  ''
  + builtins.readFile ./puredarwin.sh;
}
