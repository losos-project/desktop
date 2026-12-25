# Schizo mode's route to the Tor gateway (schizo.nix): the two libvirt
# networks it is on, the routing table that leads there, and its DNS.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./schizo-addresses.nix;
  inherit (addresses) inside uplink;
  inherit (import ./schizo-host.nix { inherit config; })
    partOf
    standalone
    table
    mark
    ;
  libvirt = config.virtualisation.libvirtd.package;

  # The two networks. Plain bridges when the network machine routes
  # them. Otherwise `open` forwarding, because libvirt's own rules for an
  # isolated or NAT network would reject what the kill switch routes here
  # from the other machines' networks, and a packet one table rejects stays
  # rejected (libvirt.nix); the kill switch is the only firewall either has.
  # No dnsmasq: the gateway's addresses are fixed and it asks no one for
  # names. The host has an address on them only when it is the one routing.
  network =
    net:
    pkgs.writeText "${net.bridge}.xml" ''
      <network>
        <name>${net.bridge}</name>
        ${lib.optionalString standalone "<forward mode='open'/>"}
        <bridge name='${net.bridge}' stp='off' delay='0'/>
        <dns enable='no'/>
        ${lib.optionalString standalone "<ip address='${net.host}' prefix='${toString net.prefix}'/>"}
      </network>
    '';

  # The ad blocker's forwarder asks these servers while the file is there,
  # and only these, without its encrypted DNS, while `forced` is there too
  # (losos-adblock's serve.rs): DNS over TLS or HTTPS to one resolver would
  # leave through the TransPort as one stream, without the DNSPort's
  # isolation or its .onion names. Both on tmpfs, so a restart clears them
  # with the person's own encrypted DNS setting untouched. Without the ad
  # blocker, resolved asks the gateway itself on its bridge, and its other
  # links' servers are past the kill switch.
  adblock = config.losos.adblock.enable;
  upstreams = "/run/losos-adblock/upstreams";
  forced = "/run/losos-adblock/upstreams-forced";

  # Port 53 on the gateway's address is redirected to Tor's DNSPort there.
  dnsOn =
    if adblock then
      ''
        mkdir -p "$(dirname ${upstreams})"
        echo "nameserver ${inside.gateway}" > ${upstreams}
        touch ${forced}
        systemctl try-restart losos-adblock.service
      ''
    else
      ''
        resolvectl dns ${inside.bridge} ${inside.gateway}
        resolvectl domain ${inside.bridge} '~.'
        resolvectl default-route ${inside.bridge} yes
        resolvectl dnsovertls ${inside.bridge} no
      '';
  dnsOff =
    if adblock then
      ''
        rm -f ${upstreams} ${forced}
        systemctl try-restart losos-adblock.service
      ''
    else
      ''
        resolvectl revert ${inside.bridge} || true
      '';

  rules = [
    "iif lo lookup main suppress_prefixlength 0"
    "iif lo lookup ${table}"
    "fwmark ${mark}/${mark} lookup main suppress_prefixlength 0"
    "fwmark ${mark}/${mark} lookup ${table}"
  ];
  # Fixed preferences, so stopping removes exactly these and starting twice
  # does not add them twice.
  rulesWith =
    verb:
    lib.concatImapStrings (i: rule: ''
      ip -4 rule ${verb} pref ${toString (15200 + i)} ${rule}${
        lib.optionalString (verb == "del") " || true"
      }
    '') rules;
in
{
  config = {
    # libvirt makes the two bridges; NetworkManager leaves them be, as it
    # does virbr0 (network.nix).
    networking.networkmanager.unmanaged = [
      "interface-name:${inside.bridge}"
      "interface-name:${uplink.bridge}"
    ];

    systemd.services.losos-schizo-network = lib.recursiveUpdate partOf {
      description = "Schizo mode's route to the Tor gateway";
      requires = [
        "losos-schizo-kill-switch.service"
        "libvirt-defaults.service"
      ];
      after = [
        "losos-schizo-kill-switch.service"
        "libvirt-defaults.service"
      ];
      path = [
        libvirt
        pkgs.iproute2
        pkgs.systemd
        pkgs.coreutils
        pkgs.gnused
      ];
      environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      # Each network is defined from the image's definition every time, so
      # an update that changes it is taken.
      script = ''
        ${builtins.readFile ./define-network.sh}
        for net in ${network inside} ${network uplink}; do
          define_network "$net"
        done
        for name in ${inside.bridge} ${uplink.bridge}; do
          [ "$(virsh -q net-info "$name" | sed -n 's/^Active: *//p')" = yes ] || virsh -q net-start "$name"
        done

      ''
      + lib.optionalString standalone ''
        ip -4 route replace default via ${inside.gateway} dev ${inside.bridge} table ${table}
        ${rulesWith "del"}
        ${rulesWith "add"}

        ${dnsOn}
      '';
      preStop =
        lib.optionalString standalone ''
          ${dnsOff}
          ${rulesWith "del"}
          ip -4 route flush table ${table} || true
        ''
        + ''
          virsh -q net-destroy ${inside.bridge} || true
          virsh -q net-destroy ${uplink.bridge} || true
        '';
    };
  };
}
