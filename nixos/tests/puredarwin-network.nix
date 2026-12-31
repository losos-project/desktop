# PureDarwin's QEMU (puredarwin.sh) gets a network that leaves this PC's
# 127.0.0.1 out, and the resolver in; the vsock its apps' windows come over;
# and the graphics card where the person's apps draw with it, but starts
# without when the card's driver can't do that. The programs here are
# stand-ins, and QEMU's writes down its arguments; it has to find passt, as
# the real one starts it by name.
{ pkgs }:

let
  standIn = pkgs.writeShellScriptBin;
  puredarwin = pkgs.callPackage ../pkgs/puredarwin.nix {
    qemu_kvm = standIn "qemu-system-x86_64" ''
      command -v passt > /dev/null || exit 1
      printf '%s\n' "$*" >> "$HOME/started"
      # A driver without what it takes.
      ! [[ -e $HOME/broken && $* == *virtio-gpu-gl-pci* ]]
    '';
    losos-draws-with-card = standIn "losos-draws-with-card" ''
      [ "$1" = org.derisk.macos ] && [ -e "$HOME/card" ]
    '';
    puredarwin-predeploy = standIn "puredarwin-predeploy" ''echo "$1" >> "$HOME/predeployed"'';
    puredarwin-apps = standIn "puredarwin-apps" "";
    losos-guest-sleep = standIn "losos-guest-sleep" "";
    # It listens until QEMU has gone.
    vhost-device-vsock = standIn "vhost-device-vsock" ''
      while [ "$1" != --socket ]; do shift; done
      exec ${pkgs.lib.getExe pkgs.socat} UNIX-LISTEN:"$2" /dev/null
    '';
  };
in
pkgs.runCommand "losos-puredarwin-network" { } ''
  export HOME=$PWD XDG_RUNTIME_DIR=$PWD/run
  # Its disk is there, so nothing is downloaded.
  mkdir -p .local/share/puredarwin
  touch .local/share/puredarwin/disk.img
  run() {
    rm -f started
    ${puredarwin}/bin/puredarwin run
    cat started
  }

  run
  nic=$(grep -o 'passt,[^ ]*' started)
  grep ',map-host-loopback=none' <<< "$nic"
  # DHCP names 10.0.2.3; passt forwards those queries to resolved.
  grep ',dns=10.0.2.3' <<< "$nic"
  grep ',dns-forward=10.0.2.3' <<< "$nic"
  grep ',dns-host=127.0.0.53' <<< "$nic"
  grep -e '-device vhost-user-vsock-pci' started
  grep -e '-vga std' started

  touch card
  run
  grep virtio-gpu-gl-pci started
  [ "$(wc -l < started)" = 1 ]

  touch broken
  run
  [ "$(wc -l < started)" = 2 ]
  tail -n 1 started | grep -e '-vga std'

  # The disk is added to once, not at each start.
  [ "$(cat predeployed)" = "$HOME/.local/share/puredarwin/disk.img" ]
  touch $out
''
