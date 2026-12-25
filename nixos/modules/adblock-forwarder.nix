# Every program's DNS through the ad blocker's forwarder on this machine
# (adblock.nix): the link resolved asks it over, its socket and its service.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.adblock;
  # With the network machine (network-machine.nix), the forwarder runs
  # there, for the host and every machine alike, and the host asks it as
  # its one DNS server; the host keeps fetching and compiling the lists,
  # which the machine reads from a share.
  inMachine = config.losos.machines.network.enable or false;
  # On the dummy link below, not loopback: resolved asks a link's server
  # through that link, so the forwarder listens on an address the link
  # itself holds. Link-local, so nothing past this machine routes to it.
  address = "169.254.153.53";
  hardening = import ./adblock-hardening.nix;
in
{
  config = lib.mkIf cfg.enable {
    # A dummy link whose one DNS server is the forwarder, for `~.`, every
    # domain. Its negative priority shuts out every other connection's
    # servers and domains, so resolved has no other server to ask and sends
    # everything here; the forwarder asks NetworkManager for the networks'
    # servers and sends each query there (serve.rs). A local network's own
    # names still resolve, through its server, but a bare name no longer
    # gets the network's search domain appended. DNS over TLS cannot reach
    # a forwarder that speaks plain DNS, so resolved's is off: the
    # forwarder encrypts instead, on the way out, with DNS over HTTPS or
    # TLS to servers it can verify, where resolved's "opportunistic" mode
    # took whatever the network's server offered and fell back to plain on
    # most networks.
    #
    # networkd ran the links before (network.nix), and this took the
    # default route from each of them and made the forwarder resolved's
    # global server. The forwarder read the networks' servers from
    # resolved's resolv.conf, which leaves out a link that is not a default
    # route, so it forwarded to nothing and every name failed.
    networking.networkmanager.ensureProfiles.profiles.losos-adblock = lib.mkIf (!inMachine) {
      connection = {
        id = "losos-adblock";
        type = "dummy";
        interface-name = "adblock0";
      };
      ipv4 = {
        method = "manual";
        address1 = "${address}/32";
        dns = "${address};";
        dns-search = "~.;";
        dns-priority = -100;
      };
      ipv6.method = "disabled";
    };
    services.resolved.settings.Resolve.DNSOverTLS = lib.mkForce "no";

    systemd.sockets.losos-adblock = lib.mkIf (!inMachine) {
      description = "losos-adblock DNS forwarder";
      wantedBy = [ "sockets.target" ];
      # resolved starts before sysinit.target, and a socket's default
      # dependencies order it after sysinit.target, so ordering this one
      # before resolved made a cycle systemd broke by dropping resolved's
      # start. Without them it is ready as early as resolved needs it, and
      # FreeBind lets it listen before the dummy link holds the address.
      unitConfig.DefaultDependencies = false;
      before = [
        "systemd-resolved.service"
        "sockets.target"
        "shutdown.target"
      ];
      conflicts = [ "shutdown.target" ];
      listenDatagrams = [ "${address}:53" ];
      listenStreams = [ "${address}:53" ];
      socketConfig.FreeBind = true;
    };

    systemd.services.losos-adblock = lib.mkIf (!inMachine) {
      description = "losos-adblock DNS forwarder";
      requires = [ "losos-adblock.socket" ];
      # nmcli, which the forwarder asks for the networks' servers.
      path = [ config.networking.networkmanager.package ];
      # Only a reader of its blocklist and of NetworkManager over D-Bus, and a
      # sender of DNS.
      serviceConfig = hardening // {
        ExecStart = "${lib.getExe pkgs.losos-adblock} serve";
        Restart = "always";
        MemoryDenyWriteExecute = true;
      };
    };
  };
}
