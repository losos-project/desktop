# The Compose file macOS app support's container starts from
# (macos-app-support.nix), less what the setup fills in per person: its
# memory, processors, GPU and folders.
#
# The app server's port goes into macOS over QEMU's user network
# (USER_PORTS) and is bound here on 127.0.0.1 only; the web viewer, which
# shows macOS's own screen for its Setup Assistant, goes to any free port,
# read back from Podman.
{ image, port }:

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
      };
      cap_add = [ "NET_ADMIN" ];
      ports = [
        "127.0.0.1::8006"
        "127.0.0.1:${port}:${port}"
      ];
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
