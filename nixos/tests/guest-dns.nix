# Guest DNS through passt and pasta (guest-dns.nix, puredarwin.sh): DHCP
# names 10.0.2.3, queries go to resolved, and the guest cannot open
# 127.0.0.1. PureDarwin's nic is checked in puredarwin-network.nix.
{ pkgs }:

let
  guestDns = import ../pkgs/guest-dns.nix;
  windows = import ../pkgs/windows-container.nix {
    image = "windows";
    port = "7181";
    guestPort = "7180";
  };
  macos = import ../pkgs/macos-container.nix {
    image = "macos";
    port = "7180";
  };
in
pkgs.runCommand "losos-guest-dns" { } ''
  grep -F '${guestDns.pasta}' ${windows} ${macos}
  grep -F '"${guestDns.guest}"' ${windows} ${macos}
  grep -F '"DNS":"${guestDns.guest}"' ${windows} ${macos}
  grep -F -- '-dns-server ${guestDns.host}' ${../pkgs/android-app-support/pixel.sh}
  grep -F 'const GUEST_DNS: &str = "${guestDns.guest}"' ${../../src/losos-app-machine/src/walls.rs}
  grep -F 'const HOST_DNS: &str = "${guestDns.host}"' ${../../src/losos-app-machine/src/walls.rs}
  grep -A 1 -F '"--map-host-loopback",' ${../../src/losos-app-machine/src/walls.rs} | grep -F '"none"'
  grep -A 1 -F '"--dns-host",' ${../../src/losos-app-machine/src/walls.rs} | grep -F 'HOST_DNS'
  grep -F -- '--dns-host' ${../patches/crun-app-machines.patch}
  grep -F -- '--map-host-loopback' ${../patches/crun-app-machines.patch}
  grep -F '${guestDns.guest}' ${../patches/crun-app-machines.patch}
  grep -F 'dns=${guestDns.guest}' ${../pkgs/puredarwin.sh}
  grep -F 'dns-host=${guestDns.host}' ${../pkgs/puredarwin.sh}
  touch $out
''
