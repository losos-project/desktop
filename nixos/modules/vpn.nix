# sys-vpn (docs/vpn.md), the host's half: a disposable machine every
# connection of the PC goes through while the person has set a VPN, one
# provider's WireGuard tunnel (nixos/guest/vpn.nix). The network machine
# hands it the host's and the other machines' connections and routes its
# uplink (losos-netd's vpn.rs); in schizo mode it is the Tor gateway's
# uplink it hands over, so Tor runs inside the VPN.
#
#   losos-vpn providers         the providers it takes, with their owners
#   losos-vpn status            the provider set, and whether sys-vpn runs
#   losos-vpn set <provider>    the provider's WireGuard file on stdin
#   losos-vpn off               back to the network's own way out
#
# The choice is /var/lib/losos-vpn, whose tunnel file is root's alone, and
# every unit below runs only while it holds one. vpn-hold.nix tells the
# network machine that a VPN is set. The PC half only, with the network
# machine: it is what routes to sys-vpn.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  addresses = import ./vpn-addresses.nix;
  network = import ./network-addresses.nix;
  inherit (addresses) inside uplink share;
  libvirt = config.virtualisation.libvirtd.package;
  name = "sys-vpn";
  netName = "sys-net";
  stateDir = "/var/lib/losos-vpn";
  tunnel = "${stateDir}/tunnel.conf";

  libvirtNetwork = import ./libvirt-bridge.nix { inherit pkgs; };
  bridges = [
    "losos-bridge-${inside.bridge}.service"
    "losos-bridge-${uplink.bridge}.service"
  ];

  # Every unit runs only while a VPN is set, stops with the target, and
  # starts again with it.
  partOf = {
    unitConfig.ConditionPathExists = tunnel;
    partOf = [ "losos-vpn.target" ];
    wantedBy = [ "losos-vpn.target" ];
  };
in
{
  imports = [
    ./admin-call.nix
    ./vpn-hold.nix
  ];

  config = lib.mkIf config.losos.machines.network.enable {
    environment.systemPackages = [ pkgs.losos-vpn ];

    # Root's half of `losos-vpn set|off`.
    losos.adminCalls.losos-vpn = {
      command = lib.getExe pkgs.losos-vpn;
      purpose = "change the VPN every connection goes through";
      # systemctl, to start and stop losos-vpn.target.
      path = [ config.systemd.package ];
    };

    systemd.tmpfiles.rules = [
      # Which provider is set is anyone's to read (`losos-vpn status`).
      "d ${stateDir} 0711 root root -"
      "z ${stateDir}/provider 0644 root root -"
      # sys-vpn's copy, the one directory of the host's it sees besides
      # the store. Only root's and QEMU's, which reads it for the machine:
      # the file holds the tunnel's private key.
      "d ${share.hostDir} 0750 root qemu-libvirtd -"
    ];

    # The network machine and sys-vpn hold every address on them, all fixed.
    losos.machineNetworks = {
      ${inside.bridge}.mac = "52:54:00:4c:1e:13";
      ${uplink.bridge}.mac = "52:54:00:4c:1e:14";
    };
    systemd.services."losos-bridge-${inside.bridge}".partOf = [ "losos-vpn.target" ];
    systemd.services."losos-bridge-${uplink.bridge}".partOf = [ "losos-vpn.target" ];

    systemd.targets.losos-vpn = {
      description = "A VPN: every connection through sys-vpn";
      wantedBy = [ "multi-user.target" ];
      unitConfig.ConditionPathExists = tunnel;
    };

    systemd.services.losos-vpn-network = lib.recursiveUpdate partOf {
      description = "sys-vpn's networks and its tunnel file";
      requires = [ "libvirt-defaults.service" ] ++ bridges;
      after = [ "libvirt-defaults.service" ] ++ bridges;
      path = [
        libvirt
        pkgs.coreutils
        pkgs.gnused
      ];
      environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      script = ''
        ${builtins.readFile ./define-network.sh}
        define_network ${libvirtNetwork inside.bridge inside.bridge}
        define_network ${libvirtNetwork uplink.bridge uplink.bridge}
        for name in ${inside.bridge} ${uplink.bridge}; do
          [ "$(virsh -q net-info "$name" | sed -n 's/^Active: *//p')" = yes ] || virsh -q net-start "$name"
        done
        install -m 0640 -g qemu-libvirtd ${tunnel} ${share.hostDir}/tunnel.conf
      '';
      preStop = ''
        rm -f ${share.hostDir}/tunnel.conf
        virsh -q net-destroy ${inside.bridge} || true
        virsh -q net-destroy ${uplink.bridge} || true
      '';
    };

    # The network machine joins both networks, as sys-vpn's router on its
    # uplink and the host's stand-in on its inside. It routes to sys-vpn once
    # it has the link, and nowhere without.
    systemd.services.losos-net-vpn = lib.recursiveUpdate partOf {
      description = "Route the network machine through sys-vpn";
      partOf = [
        "losos-vpn.target"
        "losos-service-machine-${netName}.service"
      ];
      # Not without the hold, or `losos-vpn set` would report a VPN that the
      # network machine was not told of.
      requires = [
        "losos-vpn-hold.service"
        "losos-vpn-network.service"
        "losos-service-machine-${netName}.service"
      ];
      after = [
        "losos-vpn-hold.service"
        "losos-vpn-network.service"
        "losos-service-machine-${netName}.service"
        "losos-vm-call-relay.service"
      ];
      path = [
        libvirt
        pkgs.losos-vm-call
        pkgs.coreutils
        pkgs.gnugrep
      ];
      environment.LIBVIRT_DEFAULT_URI = "qemu:///system";
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      script = ''
        attach() {
          virsh -q domiflist ${netName} | grep -qi "$2" ||
            virsh -q attach-interface ${netName} network "$1" --mac "$2" --model virtio --live
        }
        attach ${inside.bridge} ${network.vpn.mac}
        attach ${uplink.bridge} ${network.vpnext.mac}
        # Within seconds by itself; at once if the machine answers.
        losos-vm-call call net-apply || true
      '';
      preStop = ''
        virsh -q detach-interface ${netName} network --mac ${network.vpn.mac} --live || true
        virsh -q detach-interface ${netName} network --mac ${network.vpnext.mac} --live || true
      '';
    };

    losos.serviceMachines.${name} = {
      module = ../guest/vpn.nix;
      title = "The VPN's machine";
      memory = 192;
      extraDevices = ''
        <filesystem type='mount' accessmode='squash'>
          <source dir='${share.hostDir}'/>
          <target dir='${share.tag}'/>
          <readonly/>
        </filesystem>
      '';
      interfaces = [
        {
          network = uplink.bridge;
          mac = addresses.machine.uplinkMac;
        }
        {
          network = inside.bridge;
          mac = addresses.machine.insideMac;
        }
      ];
    };
    systemd.services."losos-service-machine-${name}" = lib.recursiveUpdate partOf {
      requires = [ "losos-net-vpn.service" ];
      after = [ "losos-net-vpn.service" ];
    };
  };
}
