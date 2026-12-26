# The desktop in the real box test (../losos-box.nix): a person's session with
# the backups module, losos-boxes, the losos client and a keychain. `src` is the
# box's own tree.
{ src }:

{ pkgs, lib, ... }:
{
  imports = [
    ../../modules/backup.nix
    # The box's own browser for VM tests, which signs in to LosOS
    # Login and presses Accept on the consent page as matus would.
    (import "${src}/nix/tests/screens" { inherit pkgs; }).browser
  ];
  # Only the programs this test needs, and what they are built from.
  nixpkgs.overlays = [
    (final: prev: {
      inherit (import ../../pkgs final prev)
        losos-workspace
        losos
        losos-boxes
        losos-backup
        losos-machine
        ;
    })
  ];
  environment.systemPackages = [
    pkgs.losos
    pkgs.losos-boxes
    pkgs.curl
    pkgs.git
    pkgs.jq
    pkgs.libsecret
  ];
  users.users.alice = {
    isNormalUser = true;
    uid = 1000;
    # Its session bus and keychain are up without anyone logging in.
    linger = true;
  };
  # The keychain losos keeps its key and tokens in (desktop-services.nix).
  services.gnome.gnome-keyring.enable = true;

  # network.nix's mDNS, as in losos-boxes.nix: resolved with MulticastDNS
  # on the link, networkd keeping the test network's static address.
  networking.useNetworkd = true;
  systemd.network.networks."40-eth1".networkConfig.MulticastDNS = true;
  services.resolved = {
    enable = true;
    settings.Resolve.MulticastDNS = true;
  };
  networking.firewall.allowedUDPPorts = [ 5353 ];
  # Chromium under TCG beside the backups.
  virtualisation.memorySize = lib.mkForce 2560;
}
