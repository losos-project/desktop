# qemu-guest-agent starts only after losos-guest-run is installed
# (danube-machine-cd.nix): pacman's udev rule would otherwise start it
# mid-build, and the host would try to open Danube too soon.
{ pkgs }:

pkgs.runCommand "danube-machine-cd-guest-agent-order"
  {
    nativeBuildInputs = [ pkgs.gawk ];
  }
  ''
    gawk '
      /systemctl mask qemu-guest-agent\.service/ { mask = NR }
      /pacman -Syu/ { pacman = NR }
      /install -m 0755 .*\/usr\/local\/bin\/danube/ { danube = NR }
      /install -m 0755 .*\/usr\/local\/bin\/losos-guest-run/ { guest_run = NR }
      /\/etc\/losos-guest-user/ { guest_user = NR }
      /losos-waypipe\.service/ && /enable/ { waypipe = NR }
      /loginctl enable-linger/ { linger = NR }
      /systemctl unmask qemu-guest-agent\.service/ { unmask = NR }
      /systemctl enable --now qemu-guest-agent\.service/ {
        enables++
        enable = NR
      }
      END {
        if (enables != 1) {
          print "expected one enable --now of qemu-guest-agent, found " enables + 0 > "/dev/stderr"
          exit 1
        }
        if (!(mask && pacman && danube && guest_run && guest_user && waypipe && linger && unmask && enable)) {
          print "danube-machine-cd.nix is missing a step of the guest-agent order" > "/dev/stderr"
          exit 1
        }
        if (!(mask < pacman && danube < enable && guest_run < enable && guest_user < enable && waypipe < enable && linger < enable && unmask < enable && mask < enable)) {
          print "qemu-guest-agent is started before the guest machinery is in place" > "/dev/stderr"
          exit 1
        }
      }
    ' ${../modules/danube-machine-cd.nix}
    touch $out
  ''
