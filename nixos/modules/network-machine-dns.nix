# The host's DNS with the network machine (network-machine.nix): resolved
# asks the machine's forwarder, and the servers the host's own cards were
# given go to the machine.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./network-addresses.nix;
  inherit (addresses) up share;
  nm = config.networking.networkmanager.package;

  # The servers the host's network gave it, for the machine's forwarder,
  # while the host holds the cards: the machine has no other way to learn
  # them. Rewritten whenever a connection on the host changes.
  upstreams = pkgs.writeShellApplication {
    name = "losos-net-upstreams";
    runtimeInputs = [
      nm
      pkgs.coreutils
      pkgs.gawk
      config.systemd.package
    ];
    text = ''
      # mDNS on the host's link to the machine, which reflects it to the
      # networks it joins: NetworkManager tells resolved nothing here
      # (main.dns is none), so this does, each time the link comes up.
      if [ "''${1:-}" = ${up.bridge} ] && [ "''${2:-}" = up ]; then
        resolvectl mdns ${up.bridge} yes || true
      fi
      nmcli -t -f GENERAL.DEVICE,IP4.DNS,IP6.DNS device show |
        awk -F: '
          /^GENERAL.DEVICE:/ { skip = ($2 ~ /^losos-/ || $2 == "lo") }
          /^IP[46].DNS/ && !skip {
            sub(/^[^:]*:/, "")
            gsub(/\\/, "")
            if ($0 != "") print "nameserver " $0
          }
        ' > ${share}/upstreams.new
      mv ${share}/upstreams.new ${share}/upstreams
    '';
  };
in
{
  config = lib.mkIf config.losos.machines.network.enable {
    networking.networkmanager = {
      # The host's DNS is the machine's forwarder (resolved below), not
      # the servers a card's network names: those go to the machine.
      settings.main.dns = lib.mkForce "none";
      # Keeps the machine's copy of those servers current.
      dispatcherScripts = [
        {
          source = lib.getExe upstreams;
          type = "basic";
        }
      ];
    };

    # Every name, through the machine. Plain DNS, which is what its
    # forwarder speaks; DNS over TLS would have to start there.
    services.resolved.settings.Resolve = {
      DNS = up.machine;
      Domains = "~.";
      DNSOverTLS = lib.mkForce "no";
    };
  };
}
