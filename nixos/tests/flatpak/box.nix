# A LosOS box, as an app sees it: what it says of itself on its network. For
# flatpak-apps.nix.
{ ... }:
{
  imports = [ ./nearby.nix ];
  environment.etc."systemd/dnssd/losos.dnssd".text = ''
    [Service]
    Name=%H
    Type=_losos._tcp
    Port=80
    TxtText=version=v0
  '';
}
