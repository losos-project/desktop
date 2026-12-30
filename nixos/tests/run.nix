# Runs a VM test whose machines take ../modules/network.nix by itself: it sets
# losos-project/common's mDNS options, which the OS declares in
# ../common-modules.nix.
{ pkgs, common }:
test:
pkgs.testers.runNixOSTest {
  imports = [ test ];
  defaults.imports = [ common.nixosModules.mdns ];
}
