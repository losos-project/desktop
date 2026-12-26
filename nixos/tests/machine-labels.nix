# Machines kept apart by their label on libvirt's default network
# (machine-labels.nix, src/losos-machine-labels, docs/hypervisor.md,
# "Labels on the network").
#
# Each stand-in machine is a network namespace whose card is plugged into
# virbr0 the way libvirt plugs a machine's, and the hook is given the
# definition libvirt would give it, label and all. So the test checks the
# table's rules for every label at once without booting a guest per label.
# One real machine, a guest with no disk that idles in its firmware, shows
# that libvirt runs the hook and that the hook finds its card.
#
# A red machine gets an address from the host's DHCP, answers from its DNS
# and the internet, here an address past the LAN's router, and not the
# host's other services, the LAN, the LosOS boxes machine or another
# machine. A blue one reaches the host, the LAN and the other blue one and
# the boxes machine, and not the green one. A card the hook never named is
# red. A machine that stops leaves its label's set, and a table someone
# removed is back with the next machine to start.
{ lib, ... }:

let
  # Beyond the LAN, where the internet is as far as a red machine can tell.
  internetAddress = "198.51.100.1";
in
{
  name = "losos-desktop-machine-labels";

  # Stock nixpkgs with this one package, not the OS's whole overlay.
  node.pkgsReadOnly = false;

  nodes.internet =
    { pkgs, ... }:
    {
      networking.firewall.enable = false;
      environment.systemPackages = [ pkgs.python3 ];
      networking.interfaces.eth1.ipv4.addresses = [
        {
          address = internetAddress;
          prefixLength = 32;
        }
      ];
    };

  nodes.machine =
    { nodes, pkgs, ... }:
    {
      imports = [
        ../modules/libvirt.nix
        ../modules/machine-labels.nix
      ];
      nixpkgs.overlays = [
        (final: prev: {
          inherit (import ../pkgs final prev) losos-workspace losos-machine-labels;
        })
      ];

      # The image's firewall is nftables (network.nix), as libvirt's rules are.
      networking.nftables.enable = true;
      # The way to the internet's address, through the LAN's router.
      networking.interfaces.eth1.ipv4.routes = [
        {
          address = internetAddress;
          prefixLength = 32;
          via = nodes.internet.networking.primaryIPAddress;
        }
      ];

      # One of the host's own services, open to the machines' bridge.
      networking.firewall.interfaces.virbr0.allowedTCPPorts = [ 8000 ];
      systemd.services.host-service = {
        wantedBy = [ "multi-user.target" ];
        script = ''
          mkdir -p /srv && echo host > /srv/index.html
          exec ${pkgs.python3}/bin/python3 -m http.server --directory /srv 8000
        '';
      };

      environment.systemPackages = [
        pkgs.dnsutils
        pkgs.curl
        pkgs.python3
        pkgs.losos-machine-labels
        # One lease on eth0, and nothing done with it.
        (pkgs.writeShellScriptBin "dhcp-once" ''
          exec ${pkgs.busybox}/bin/udhcpc -i eth0 -n -q -t 5 -s ${pkgs.coreutils}/bin/true
        '')
      ];

      # The real machine is emulated: no nested KVM is needed.
      boot.blacklistedKernelModules = [
        "kvm_intel"
        "kvm_amd"
      ];
      virtualisation.memorySize = 2048;
    };

  testScript =
    { nodes, ... }:
    let
      lan = nodes.internet.networking.primaryIPAddress;
    in
    lib.concatStringsSep "\n" [
      (import ./machine-labels/stand-ins.nix)
      ''
        start_all()
        internet.wait_for_unit("network.target")
        machine.wait_for_unit("losos-machine-labels.service")
        machine.wait_for_unit("libvirt-defaults.service")
        machine.wait_for_unit("host-service.service")
        machine.wait_for_open_port(8000)
        machine.succeed("nft list table bridge losos-machine-labels")
        # A name the host's DNS for machines answers itself, so the answer
        # does not depend on a resolver past it.
        machine.succeed(
            "virsh net-update default add dns-host"
            " \"<host ip='10.139.122.50'><hostname>known.test</hostname></host>\" --live"
        )
      ''
      (import ./machine-labels/reach.nix { inherit internetAddress lan; })
      (import ./machine-labels/forged.nix)
      ''
        with subtest("trusted peer traffic routed through the gateway stays isolated"):
            machine.succeed(f"ip -n blue route add {green_ip}/32 via 10.139.122.1")
            not_reaches("blue", green_ip)
            machine.succeed(f"ip -n blue route add {red_ip}/32 via 10.139.122.1")
            not_reaches("blue", red_ip)
            machine.succeed(f"ip -n blue route del {green_ip}/32")
            machine.succeed(f"ip -n blue route del {red_ip}/32")
      ''
      (import ./machine-labels/hook.nix { inherit internetAddress lan; })
    ];
}
