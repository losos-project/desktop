# The test network as a real one: its router gives the address and the
# resolver over DHCP, and it is the only network there is, without the
# driver's own user-mode card beside it.
#
# The driver's IPv6 address goes as well as its IPv4 one. With either on the
# card, NetworkManager takes the card for one something else set up, and
# never asks for a lease.
{ lib, ... }:

{
  networking.interfaces.eth1 = {
    ipv4.addresses = lib.mkForce [ ];
    ipv6.addresses = lib.mkForce [ ];
  };
  virtualisation.qemu.networkingOptions = lib.mkForce [ ];
}
