# Tells the host how far Tor has got with connecting (../tor-gateway.nix,
# docs/schizo-mode.md, "The steps Settings shows"): losos-tor-status asks Tor
# on its control socket and says a percentage, a step and what is wrong, never
# which relays Tor uses.
#
# The host's root calls it over vsock (losos-vm-call), which is no network:
# nothing on the inside or the uplink reaches it, and no argument of the
# host's reaches Tor.
{ lib, pkgs, ... }:

let
  addresses = import ../../modules/schizo-addresses.nix;
  control = "/run/tor/control";
in
{
  boot.kernelModules = [ "vmw_vsock_virtio_transport" ];

  services.tor.controlSocket.enable = true;

  systemd.services.losos-tor-status = {
    description = "Tell the host how far Tor has got";
    wantedBy = [ "multi-user.target" ];
    # Not after Tor, which is only up once it has read its state: until then
    # the answer is that it does not run yet.
    after = [ "systemd-modules-load.service" ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-vm-call} serve ${toString addresses.ports.status} ${lib.getExe pkgs.losos-tor-status} ${control}";
      Restart = "always";
      DynamicUser = true;
      # Tor's control socket is its group's.
      SupplementaryGroups = [ "tor" ];
      CapabilityBoundingSet = "";
      NoNewPrivileges = true;
      PrivateDevices = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      ProtectKernelTunables = true;
      ProtectKernelModules = true;
      ProtectControlGroups = true;
      RestrictAddressFamilies = [
        "AF_UNIX"
        "AF_VSOCK"
      ];
      SystemCallFilter = [ "@system-service" ];
    };
  };
}
