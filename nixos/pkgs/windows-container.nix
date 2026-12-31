# The Compose file Windows app support's container starts from
# (windows-app-support.nix), less what the setup fills in per person: its
# account, memory, processors, language and folders.
#
# The app server's port goes into Windows over QEMU's user network
# (USER_PORTS) and is bound here on 127.0.0.1 only. Windows' screen has
# none (container-close.nix). pasta advertises 10.0.2.3 and forwards DNS
# to resolved; QEMU's user net then hands that to Windows.
{
  image,
  port,
  guestPort,
}:

let
  guestDns = import ./guest-dns.nix;
in
builtins.toFile "windows-compose.json" (
  builtins.toJSON {
    name = "windows-app-support";
    services.windows = {
      inherit image;
      container_name = "Windows";
      environment = {
        VERSION = "11";
        VERIFY = "Y"; # Or dockur takes whatever a mirror gives it.
        DISK_SIZE = "64G";
        # Once the PC runs short of memory, Windows gives back what it does
        # not use, and always keeps as much as it needs with no app open.
        BALLOONING = "Y";
        BALLOONING_MIN_MEM = "3G";
        NETWORK = "user";
        USER_PORTS = guestPort;
        DNS = guestDns.guest;
      };
      dns = [ guestDns.guest ];
      network_mode = guestDns.pasta;
      cap_add = [ "NET_ADMIN" ];
      ports = [ "127.0.0.1:${port}:${guestPort}" ];
      stop_grace_period = "120s";
      # A few times only: one that always fails is then over, and said to be.
      restart = "on-failure:5";
      devices = [ "/dev/kvm" ];
    };
  }
)
