# Danube in its own machine (docs/hypervisor.md, "The Danube machine").
#
# The browser runs in the machine `danube`, labelled green, where WPE WebKit
# is Arch's prebuilt package. The template is Arch's cloud image, pinned
# to a dated release; at the machine's first boot cloud-init
# provisions it from the CD this module attaches, doing what the Linux tools
# CD's setup.sh does by hand (docs/hypervisor.md, "Other distributions")
# and, because Arch does not package Danube, building the browser once from
# the sources and the vendored crates the same CD carries, against the
# distribution's WebKit. No patch rides along: web processes run in
# WebKit's own bwrap sandbox, inside the machine's (docs/danube.md,
# "Sandbox and hardening").
#
# Everything else is the guest machinery every machine has, so the desktop
# lists and opens Danube there as it would in the LosOS guest: the QEMU
# guest agent, a waypipe server over vsock, losos-guest-run, and the label's
# nftables.
{
  config,
  pkgs,
  ...
}:

let
  machine = "danube";
  template = "losos-danube";

  # Arch's cloud image, pinned to a dated release: "latest" would make every
  # build a different template. It boots UEFI, grows its root with cloud-init
  # over the machine's whole disk, and carries cloud-init itself, which
  # provisions the machine at its first boot from the CD below.
  archImage = pkgs.fetchurl {
    url = "https://geo.mirror.pkgbuild.com/images/v20261115.625457/Arch-Linux-x86_64-cloudimg.qcow2";
    hash = "sha256-29AoMPbrD+B+9uXtrduui1d85CltnnkRiQRwTM4KH2A=";
  };

  cd = import ./danube-machine-cd.nix { inherit pkgs machine; };
in
{
  losos.machines.foreignTemplates.${template} = {
    file = archImage;
    apps = "org.losos.Danube.desktop\tDanube";
  };

  losos.machines.system.${machine} = {
    inherit template;
    label = "green";
    # WebKit in the machine and its one build at the first boot.
    memory = 4096;
    # The OS's: out of the Machines app, its apps in the palette.
    service = true;
  };

  # The machine's provisioning CD, in its definition. It rides no boot but
  # the first (cloud-init runs user-data once per instance-id), but it stays,
  # the way an installer machine keeps its CD. An update that brings another
  # CD takes the one before away, and the machine would not start without it.
  systemd.services.losos-danube-cd = {
    description = "Give the Danube machine its provisioning CD";
    wantedBy = [ "multi-user.target" ];
    requires = [ "losos-system-machines.service" ];
    after = [ "losos-system-machines.service" ];
    path = [
      config.systemd.package
      pkgs.coreutils
      pkgs.gnused
    ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = ''
      file=/var/lib/losos-machine-definitions/${machine}/machine.xml
      [ -e "$file" ] || exit 0
      before=$(cat "$file")
      case $before in
        *losos-danube-cd.iso*)
          after=$(sed 's|/nix/store/[^/]*-losos-danube-cd\.iso|${cd}|' <<< "$before")
          ;;
        *)
          disk="<disk type='file' device='cdrom'><driver name='qemu' type='raw'/>"
          disk+="<source file='${cd}'/><target dev='sdb' bus='sata'/><readonly/></disk>"
          after=$(sed "s|</devices>|$disk</devices>|" <<< "$before")
          ;;
      esac
      [ "$after" = "$before" ] || busctl call --quiet org.losos.Machines \
        /org/losos/Machines org.losos.Machines Define s "$after"
    '';
  };

  # Buildable on its own, for checking the CD: its sources and vendored
  # crates are what the machine builds the browser from.
  system.build.lososDanubeCd = cd;
}
