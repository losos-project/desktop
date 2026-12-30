# The Compose file macOS app support's container starts from
# (macos-app-support.nix), less what the setup fills in per person: its
# memory, processors, GPU and folders.
#
# The app server's port goes into macOS over QEMU's user network
# (USER_PORTS) and is bound here on 127.0.0.1 only. macOS's own screen has
# no password, so it has no port here (losos-app-support, screen.rs). pasta
# advertises 10.0.2.3 and forwards DNS to resolved; QEMU's user net then
# hands that to macOS.
{ image, port }:

let
  guestDns = import ./guest-dns.nix;
in
builtins.toFile "macos-compose.json" (
  builtins.toJSON {
    name = "macos-app-support";
    services.macos = {
      inherit image;
      container_name = "macOS";
      environment = {
        VERSION = "15";
        DISK_SIZE = "64G";
        NETWORK = "user";
        USER_PORTS = port;
        DNS = guestDns.guest;
      };
      dns = [ guestDns.guest ];
      network_mode = guestDns.pasta;
      cap_add = [ "NET_ADMIN" ];
      ports = [ "127.0.0.1:${port}:${port}" ];
      stop_grace_period = "120s";
      # A few times only, as Windows' (windows-app-support.nix).
      restart = "on-failure:5";
      devices = [
        "/dev/kvm"
        "/dev/net/tun"
      ];
    };
  }
)
