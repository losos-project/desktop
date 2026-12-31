# Runs a VM test whose machines take ../modules/network.nix by itself: it sets
# losos-project/common's mDNS options, which the OS declares in
# ../common-modules.nix. They run on the image's kernel series.
{ pkgs, common }:
test:
pkgs.testers.runNixOSTest {
  imports = [ test ];
  defaults.imports = [
    common.nixosModules.mdns
    ./image-kernel.nix
  ];
}
