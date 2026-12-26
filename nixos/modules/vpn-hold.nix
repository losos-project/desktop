# Tells the network machine that a VPN is set (docs/vpn.md): the file `vpn`
# in its share from the host (network-machine.nix), with the provider's DNS
# servers in it. While the file is there, losos-netd lets no connection out
# but through sys-vpn, or nowhere (src/losos-netd/src/guard.rs).
#
# A unit of its own, which needs none of the VPN's others: the file is there
# before the network machine starts, stays while `losos-vpn set` starts
# everything again for another provider, and stays when one of them fails. A
# VPN that does not work leaves no way out rather than the direct one. Only
# `losos-vpn off` takes it away: it deletes the tunnel file before it stops
# the target.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  tunnel = "/var/lib/losos-vpn/tunnel.conf";
  flag = "/run/losos-net/vpn";
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    systemd.services.losos-vpn-hold = {
      description = "Hold the network machine to the VPN";
      unitConfig.ConditionPathExists = tunnel;
      partOf = [ "losos-vpn.target" ];
      wantedBy = [ "losos-vpn.target" ];
      before = [ "losos-service-machine-sys-net.service" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      path = [
        pkgs.coreutils
        pkgs.gnused
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      # An empty file says enough. The servers are the DNS line of the tunnel
      # file losos-vpn wrote, one a line.
      script = ''
        [ -e ${flag} ] || install -m 0644 /dev/null ${flag}
        if sed -n 's/^DNS = //p' ${tunnel} | tr ',' '\n' | sed 's/^ */nameserver /' > ${flag}.new; then
          chmod 0644 ${flag}.new
          mv ${flag}.new ${flag}
        fi
      '';
      postStop = ''
        [ -e ${tunnel} ] || rm -f ${flag}
      '';
    };
  };
}
