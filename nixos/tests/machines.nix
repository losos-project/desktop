# The virtual machine desktop's host and its template (machine-keeper.nix,
# machines.nix, docs/hypervisor.md), on the image's own network
# (network.nix, adblock.nix): the host takes its address and resolver from
# the LAN's DHCP and resolves names through the ad blocker, which blocks
# what its list names. losos-machine makes a machine from the template
# the image ships, the machine boots and takes an address on the machines'
# network, its user pings the host and past it and NetworkManager finds it
# online, its guest agent lists its apps, and opening one sends its window
# to the host over vsock from the address the host gave that machine, which
# is how the desktop tells whose window it is. The machine looks .local
# names up through the host, so it finds a box on the host's network that
# its own multicast could never reach past the machines' NAT. The LosOS boxes
# machine, made at boot and started once the box answers, finds that box
# through the host's resolved and offers it as an app, its keyring opens
# with the password the host keeps for it, and the first machine's
# connections to the box go through it. Then
# a Windows machine, as
# far as it goes without Windows: defined with the image's drivers CD
# and started with its TPM.
#
# The desktop's own half, the gate that hands that connection to the
# machine's waypipe client and the compositor that labels the window, is
# derisk's and is tested there; here a listener on the same port stands in
# for it and records who connected.
#
# Only the host's modules, not the whole image. The machine runs under TCG:
# the test VM's KVM modules are kept out, so losos-machine defines it to
# emulate rather than rely on nested virtualisation the runner may not give.
{ lib, ... }:

{
  name = "losos-desktop-machines";

  # The modules' packages, the guest template's among them, come from the
  # OS's overlay: the same derivations the image builds.
  node.pkgsReadOnly = false;

  nodes = {
    inherit (import ./machines/lan.nix) lanbox internet;
  };

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ./dhcp-only.nix
        ./emulated-guests.nix
        # The image's own network: NetworkManager with resolved, the
        # firewall, and the ad blocker's forwarder every name goes through.
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/machine-networks.nix
        ../modules/machine-keeper.nix
        ../modules/machines.nix
        # The LosOS boxes machine is the only one that talks to boxes: the
        # host has neither losos nor losos-boxes' service of its own.
        ../modules/losos-boxes.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      # The machines' dnsmasq passes their queries to the host's
      # resolved through /etc/resolv.conf, as on the image, and resolved
      # sends them on through the ad blocker.
      # One name the ad blocker blocks; the daily lists are out of reach.
      losos.adblock.lists = lib.mkForce [ "/etc/losos-adblock/test-list" ];
      environment.etc."losos-adblock/test-list".text = "||ads.example^\n";

      virtualisation = {
        cores = 4;
        # The two machines it runs at once, and itself.
        memorySize = 6144;
        # The template is copied among the machines' disks and the machine's
        # disk grows on top of it.
        diskSize = 12 * 1024;
      };

      # What the desktop's gate does first: accept on vsock port 7350 and
      # learn the peer's address, which the kernel stamps on the connection.
      environment.etc."vsock-listen.py".text = ''
        import socket, sys
        listener = socket.socket(socket.AF_VSOCK, socket.SOCK_STREAM)
        listener.bind((socket.VMADDR_CID_ANY, 7350))
        listener.listen()
        connection, (cid, port) = listener.accept()
        with open(sys.argv[1], "w") as peer:
            peer.write(str(cid))
      '';

      environment.systemPackages = [ pkgs.python3 ];

      # The host makes the LosOS boxes machine at boot and starts it once a
      # box answers, and the LAN's box answers from the start. Started by
      # hand here instead, so it does not boot beside `work` under TCG.
      systemd.services.losos-boxes-wake.wantedBy = lib.mkForce [ ];
    };

  testScript = lib.concatStringsSep "\n" [
    (builtins.readFile ./qemu-user.py)
    ''
      import base64
      import json
      import re
      import shlex
      import time

      definitions = "/var/lib/losos-machine-definitions"
      images = "/var/lib/libvirt/images"
      guest_run = "/run/current-system/sw/bin/losos-guest-run"

      def asked(command, domain):
          """What asks a machine's agent, over the bus as the desktop does."""
          return (
              "busctl --json=short call org.losos.Machines /org/losos/Machines"
              f" org.losos.Machines Agent ssu {domain} {shlex.quote(json.dumps(command))} 10"
          )

      def agent(command, domain="work"):
          reply = machine.succeed(asked(command, domain))
          return json.loads(json.loads(reply)["data"][0])["return"]

      def wait_for_agent(domain):
          machine.wait_until_succeeds(asked({"execute": "guest-ping"}, domain), timeout=900)

      def wait_until_runs(domain):
          machine.wait_for_file(f"/run/losos-machines/{domain}.xml", timeout=120)

      def uuid_of(domain):
          return machine.succeed(f"sed -n 's|.*<uuid>\\(.*\\)</uuid>.*|\\1|p' {definitions}/{domain}/machine.xml").strip()

      def shut_down(domain):
          machine.succeed(f"losos-machine stop {domain}")
          machine.wait_until_fails(f"test -e /run/losos-machines/{domain}.xml", timeout=120)

      def in_guest(path, *args, domain="work"):
          """Runs a program in the machine through its agent, as the desktop does."""
          pid = agent({
              "execute": "guest-exec",
              "arguments": {"path": path, "arg": list(args), "capture-output": True},
          }, domain)["pid"]
          for _ in range(120):
              status = agent({"execute": "guest-exec-status", "arguments": {"pid": pid}}, domain)
              if status["exited"]:
                  out = base64.b64decode(status.get("out-data", "")).decode()
                  err = base64.b64decode(status.get("err-data", "")).decode()
                  assert status["exitcode"] == 0, f"{path} {args} failed: {err}"
                  return out
              time.sleep(1)
          raise Exception(f"{path} {args} did not finish")

      def address_of(name):
          """The address DHCP gave a machine, by its card's MAC."""
          mac = f"$(sed -n \"s/.*<mac address='\\([^']*\\)'.*/\\1/p\" /run/losos-machines/{name}.xml)"
          lease = f'grep -i " {mac} " /var/lib/losos-machine-network/leases | cut -d" " -f3'
          machine.wait_until_succeeds(f"{lease} | grep -q '^10.139.122.'", timeout=300)
          return machine.succeed(lease).strip()

      start_all()
      machine.wait_for_unit("losos-machine-dns.service")

      with subtest("the host resolves names through the ad blocker, which blocks"):
          internet.wait_for_unit("dnsmasq.service")
          machine.wait_until_succeeds("nmcli -t -f IP4.DNS device show eth1 | grep -q 192.168.1.", timeout=120)
          # The networks' servers route nothing by themselves: the dummy link
          # is resolved's one way out, and it is the forwarder.
          status = machine.succeed("resolvectl status")
          print(status)
          adblock = [link for link in status.split("\nLink ") if "(adblock0)" in link]
          assert adblock and "DNS Servers: 169.254.153.53" in adblock[0], status
          internet_ip = internet.succeed("ip -4 -o addr show eth1 | awk '{print $4}' | cut -d/ -f1").strip()
          machine.wait_until_succeeds(f"getent hosts nmcheck.gnome.org | grep -q {internet_ip}", timeout=60)
          machine.succeed("ping -c1 -W10 nmcheck.gnome.org")
          machine.succeed("systemctl start losos-adblock-update.service")
          machine.wait_until_succeeds("getent ahostsv4 ads.example | grep -q '^0.0.0.0'", timeout=60)
          # NetworkManager leaves the machines' bridge alone.
          machine.succeed("nmcli -t -f DEVICE,STATE device | grep -qx 'virbr0:unmanaged'")
          # network.nix turns mDNS on for every link NetworkManager hands resolved.
          machine.succeed("resolvectl mdns eth1 | grep -q ': yes'")

      with subtest("the host is ready for machines"):
          machine.succeed("systemctl is-active losos-bridge-virbr0.service losos-machine-dns.service")
          root_only = "test \"$(stat -c %a:%U /dev/vhost-vsock)\" = 600:root"
          machine.succeed(root_only, "udevadm trigger --settle /dev/vhost-vsock", root_only)
          machine.fail("runuser -u nobody -- sh -c ': < /dev/vhost-vsock'")
          machine.succeed("test -f /run/current-system/sw/share/losos/machines/losos-guest.qcow2")
          machine.fail("test -e /dev/kvm")
    ''
    (import ./machines/work.nix)
    (import ./machines/boxes.nix)
    ''
      with subtest("losos-machine removes it and keeps the template"):
          machine.succeed("losos-machine remove work")
          machine.fail(f"test -e {definitions}/work")
          machine.fail(f"test -e {images}/pm-machine-work.qcow2")
          machine.succeed(f"ls {images} | grep -q '^pm-template-losos-guest-'")
    ''
    (import ./machines/windows.nix)
  ];
}
