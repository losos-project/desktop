# A machine's network (../common.nix): one card on libvirt's default network,
# with the host's resolver for every name.
{ lib, ... }:

{
  # NetworkManager with NixOS's defaults, as on the host (network.nix): it
  # takes the address and the host's resolver from libvirt's default
  # network by DHCP and hands DNS to resolved. Apps a person installs here
  # ask it whether they are online, through GLib or the portal.
  networking.networkmanager.enable = true;
  services.resolved.enable = true;
  # A machine has one virtio network card and no Wi-Fi or modem, which the
  # NetworkManager module would otherwise bring wpa_supplicant and
  # ModemManager for.
  networking.wireless.enable = lib.mkForce false;
  networking.modemmanager.enable = false;

  # .local names are the host's to look up (docs/hypervisor.md, "Names on
  # the network"). libvirt's NAT carries no multicast between the machine
  # and the host's own networks, so an mDNS query asked here would reach
  # only the other machines on virbr0 and never a box on the host's LAN.
  # Asked of the host's resolver instead, libvirt's dnsmasq hands it to
  # resolved on the host, which asks every network the host is on. resolved
  # sends .local to a unicast server only on a link that names it as a
  # routing domain, hence ~local in the card's NetworkManager profile; and
  # with mDNS and LLMNR off there and in resolved, the machine neither
  # answers nor announces on virbr0, so the host's answer is the only one.
  services.resolved.settings.Resolve = {
    MulticastDNS = false;
    LLMNR = false;
  };
  networking.networkmanager.ensureProfiles.profiles.libvirt = {
    connection = {
      id = "libvirt";
      type = "ethernet";
      mdns = 0;
      llmnr = 0;
    };
    ipv4 = {
      method = "auto";
      dns-search = "~local";
    };
    ipv6.method = "auto";
  };
  # That profile is the card's, so NetworkManager makes no "Wired
  # connection 1" of its own beside it.
  networking.networkmanager.settings.main.no-auto-default = "*";
}
