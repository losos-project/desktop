# PureDarwin's QEMU (puredarwin.sh) gets a network that leaves this PC's
# 127.0.0.1 out, and the resolver in. The QEMU here is a stand-in that writes
# down its arguments; it has to find passt, as the real one starts it by name.
{ pkgs }:

let
  puredarwin = pkgs.callPackage ../pkgs/puredarwin.nix {
    qemu_kvm = pkgs.writeShellScriptBin "qemu-system-x86_64" ''
      command -v passt > /dev/null || exit 1
      while [ "$1" != -nic ]; do shift; done
      echo "$2" > "$HOME/nic"
    '';
  };
in
pkgs.runCommand "losos-puredarwin-network" { } ''
  export HOME=$PWD XDG_RUNTIME_DIR=$PWD/run
  # Its disk is there, so nothing is downloaded.
  mkdir -p .local/share/puredarwin
  touch .local/share/puredarwin/disk.img
  ${puredarwin}/bin/puredarwin run
  cat nic
  grep '^passt,' nic
  grep ',map-host-loopback=none' nic
  # DHCP names 10.0.2.3; passt forwards those queries to resolved.
  grep ',dns=10.0.2.3' nic
  grep ',dns-forward=10.0.2.3' nic
  grep ',dns-host=127.0.0.53' nic
  touch $out
''
