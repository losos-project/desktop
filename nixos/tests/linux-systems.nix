# Ubuntu and Fedora app support (docs/linux-apps.md) from Set up to Stop: the
# download goes on when its line breaks and is checked, the disk is made, and
# QEMU is told what it should be. Then the CD of each system: cloud-init, sh and
# the desktop take what is on it.
#
# There is no Ubuntu here, and curl, systemd and QEMU are stand-ins
# (linux-systems/stand-in.sh).
{ pkgs }:

let
  inherit (pkgs) lib;
  inherit (pkgs.extend (import ../pkgs)) linux-systems vhost-device-vsock virtiofsd;
  names = [
    "curl"
    "df"
    "losos-draws-with-card"
    "notify-send"
    "qemu-img"
    "qemu-system-x86_64"
    "sha256sum"
    "systemctl"
    "vhost-device-vsock"
    "virtiofsd"
  ];
  standIns = pkgs.runCommand "stand-ins" { } ''
    mkdir -p $out/bin
    { echo "#!${pkgs.runtimeShell}"; cat ${./linux-systems/stand-in.sh}; } > $out/bin/stand-in
    chmod +x $out/bin/stand-in
    for name in ${toString names}; do ln -s stand-in $out/bin/$name; done
  '';
  # Those that say what is wrong with their options before they do anything.
  helpers = pkgs.symlinkJoin {
    name = "helpers";
    paths = map lib.getBin [
      vhost-device-vsock
      virtiofsd
    ];
  };
in
pkgs.runCommand "losos-linux-systems"
  {
    nativeBuildInputs = [
      pkgs.cloud-init
      pkgs.desktop-file-utils
      pkgs.jq
      pkgs.libisoburn
      pkgs.shellcheck
      pkgs.socat
      pkgs.util-linux
    ];
    env = {
      STAND_INS = standIns;
      HELPERS = "${helpers}/bin";
      PROGRAM = lib.getExe linux-systems.programs;
      LINUX_SYSTEMS_SEEDS = linux-systems.seeds;
      IMAGE = "${../../src/linux-systems/src/image.rs}";
    };
  }
  ''
    ${pkgs.runtimeShell} -euo pipefail ${./linux-systems/steps.sh}
    touch $out
  ''
