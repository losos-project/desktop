# Guest DNS through passt and pasta: DHCP names 10.0.2.3, queries go to
# resolved on this PC. map-host-loopback is none, so the guest cannot open
# 127.0.0.1. PureDarwin's QEMU nic uses the same three (puredarwin.sh).
rec {
  guest = "10.0.2.3";
  host = "127.0.0.53";
  pasta = "pasta:--map-guest-addr,none,--map-host-loopback,none,--dns,${guest},--dns-forward,${guest},--dns-host,${host}";
}
