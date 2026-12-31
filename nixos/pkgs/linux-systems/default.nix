# linux-systems (docs/linux-apps.md): Ubuntu and Fedora, each a virtual
# machine of the person's own, and `ubuntu-app-support` and
# `fedora-app-support`, which the desktop's apps for them run.
#
# The programs are src/linux-systems. This gives the one for this PC what it
# starts, and the disk that a new machine reads what it is to be from
# (seed.nix), on which the other one is named.
{
  lib,
  losos-workspace,
  callPackage,
  makeWrapper,
  runCommand,
  coreutils,
  curl,
  libnotify,
  losos-draws-with-card,
  passt,
  qemu_kvm,
  systemd,
  vhost-device-vsock,
  virtiofsd,
  vulkan-loader,
  waypipe,
}:

let
  # Both halves, tested on made-up disks.
  programs = losos-workspace.member {
    pname = "linux-systems";
    doCheck = true;
    meta.mainProgram = "linux-systems";
  };
  seeds = callPackage ./seed.nix { inherit programs; };
in
runCommand "linux-systems-${programs.version}"
  {
    nativeBuildInputs = [ makeWrapper ];
    passthru = { inherit programs seeds; };
    meta = {
      description = "Ubuntu's and Fedora's apps as windows of their own";
      license = lib.licenses.agpl3Plus;
      platforms = [ "x86_64-linux" ];
      mainProgram = "linux-systems";
    };
  }
  ''
    makeWrapper ${programs}/bin/linux-systems $out/bin/linux-systems \
      --set LINUX_SYSTEMS_SEEDS ${seeds} \
      --set LINUX_SYSTEMS_VULKAN ${vulkan-loader}/lib \
      --prefix PATH : ${
        lib.makeBinPath [
          coreutils
          curl
          libnotify
          losos-draws-with-card
          passt
          # The QEMU every machine runs in, already in the image.
          qemu_kvm
          systemd
          vhost-device-vsock
          virtiofsd
          waypipe
        ]
      }
    for system in ubuntu fedora; do
      makeWrapper $out/bin/linux-systems $out/bin/$system-app-support --add-flags $system
    done
  ''
