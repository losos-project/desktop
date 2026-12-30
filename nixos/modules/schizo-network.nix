# Schizo mode's route to the Tor gateway (schizo.nix): the two networks it
# is on, the routing table that leads there, and its DNS.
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

  libvirtNetwork = import ./libvirt-bridge.nix { inherit pkgs; };

  # Fenced by the kill switch before either is there, and gone with the mode.
  bridgeOf = {
    after = [ "losos-schizo-kill-switch.service" ];
    partOf = [ "losos-schizo.target" ];
  };
  bridges = [
    "losos-bridge-${inside.bridge}.service"
    "losos-bridge-${uplink.bridge}.service"
  ];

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
    # The two bridges (machine-networks.nix). The gateway's addresses are
    # fixed and it asks no one for names. The host has an address on them only
    # when it is the one routing, and the kill switch is the only firewall
    # either has.
    losos.machineNetworks = {
      ${inside.bridge} = {
        mac = "52:54:00:4c:1e:11";
        address = lib.mkIf standalone "${inside.host}/${toString inside.prefix}";
      };
      ${uplink.bridge} = {
        mac = "52:54:00:4c:1e:12";
        address = lib.mkIf standalone "${uplink.host}/${toString uplink.prefix}";
      };
    };
    systemd.services."losos-bridge-${inside.bridge}" = bridgeOf;
    systemd.services."losos-bridge-${uplink.bridge}" = bridgeOf;

    systemd.services.losos-schizo-network = lib.recursiveUpdate partOf {
      description = "Schizo mode's route to the Tor gateway";
      requires = [
        "losos-schizo-kill-switch.service"
        "libvirt-defaults.service"
      ]
      ++ bridges;
      after = [
        "losos-schizo-kill-switch.service"
        "libvirt-defaults.service"
      ]
      ++ bridges;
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
        define_network ${libvirtNetwork inside.bridge inside.bridge}
        define_network ${libvirtNetwork uplink.bridge uplink.bridge}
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
