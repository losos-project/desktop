# The Tor gateway's way out through an edge (../tor-gateway.nix,
# docs/schizo-mode.md, "Through an edge"), while the host has set one.
{ lib, pkgs, ... }:

let
  addresses = import ../../modules/schizo-addresses.nix;
  inherit (addresses) edge ports;
  edgeFile = "${edge.gatewayDir}/${edge.file}";
in
{
  # The edge the host chose, if any, in a share of the host's own: present
  # while schizo mode must leave through that edge, gone otherwise. Never
  # cached, so the host's change is what the next read sees.
  fileSystems.${edge.gatewayDir} = {
    device = edge.share;
    fsType = "9p";
    options = [
      "ro"
      "trans=virtio"
      "version=9p2000.L"
      "cache=none"
      "nofail"
    ];
  };

  # The chain itself: every connection the edge chain rule sends here goes
  # through Tor to the edge's onion and out from the edge, or nowhere. It
  # reads the edge from the share for each connection and refuses one
  # without it, so a chain that cannot reach the edge fails closed instead
  # of falling back to the TransPort. Root for the file, which is the
  # host's root's own, and nothing else.
  systemd.services.losos-edge-chain = {
    description = "Schizo mode's way out through an edge";
    wantedBy = [ "multi-user.target" ];
    after = [ "tor.service" ];
    unitConfig.RequiresMountsFor = [ edge.gatewayDir ];
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-edge-chain} --listen ${addresses.inside.gateway}:${toString ports.edge} --tor 127.0.0.1:${toString ports.socks} --config ${edgeFile}";
      Restart = "always";
      CapabilityBoundingSet = "";
      NoNewPrivileges = true;
      PrivateTmp = true;
      PrivateDevices = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      ProtectKernelTunables = true;
      ProtectKernelModules = true;
      ProtectControlGroups = true;
      RestrictAddressFamilies = [ "AF_INET" ];
      SystemCallFilter = [ "@system-service" ];
    };
  };

  # Points the inside's TCP at the chain while the host has set an edge,
  # and back at the TransPort when it has not. The host changes the file
  # through 9p, which tells no inotify here, so this looks every two
  # seconds. Its first look is done before Tor starts, so a gateway that
  # boots with an edge set never sends a connection past it.
  systemd.services.losos-edge-select = {
    description = "Send schizo mode through the edge while one is set";
    wantedBy = [ "multi-user.target" ];
    before = [ "tor.service" ];
    after = [ "nftables.service" ];
    requires = [ "nftables.service" ];
    unitConfig.RequiresMountsFor = [ edge.gatewayDir ];
    path = [ pkgs.nftables ];
    script = ''
      follow() {
        if [ -e ${edgeFile} ]; then want=on; else want=off; fi
        if nft list chain ip gateway-nat edge | grep -q redirect; then have=on; else have=off; fi
        [ "$want" = "$have" ] && return
        if [ "$want" = on ]; then
          nft add rule ip gateway-nat edge meta l4proto tcp redirect to :${toString ports.edge}
        else
          nft flush chain ip gateway-nat edge
        fi
        echo "edge $want"
      }
      follow
      # Started; from here on, follow the host.
      systemd-notify --ready
      while sleep 2; do follow; done
    '';
    serviceConfig = {
      Type = "notify";
      NotifyAccess = "all";
      Restart = "always";
    };
  };
}
