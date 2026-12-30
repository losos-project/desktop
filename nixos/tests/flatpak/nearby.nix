# mDNS as network.nix has it, with networkd in NetworkManager's place as in
# losos-boxes.nix. For flatpak-apps.nix.
{ ... }:
{
  networking.useNetworkd = true;
  systemd.network.networks."40-eth1".networkConfig.MulticastDNS = true;
  services.resolved = {
    enable = true;
    settings.Resolve.MulticastDNS = true;
  };
  networking.firewall.allowedUDPPorts = [ 5353 ];
}
