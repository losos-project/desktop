# Network cards on a PC with an IOMMU (network-machine.nix, losos-nmcli.sh,
# docs/network-machine.md): the network machine is given the card the PC starts
# with, and `nmcli`, which Settings' Network page asks, lists that one. A card
# plugged in while the PC runs stays on the host, and is listed beside it.
#
# The cards are Intel's, as QEMU emulates them. Its own virtio ones write to
# memory past the IOMMU, so they are of no use to a machine inside.
{ lib, ... }:

{
  name = "losos-desktop-network-cards";

  node.pkgsReadOnly = false;

  nodes.lan = import ./service-machines/lan.nix;

  nodes.host =
    { pkgs, ... }:
    {
      imports = [
        ./emulated-guests.nix
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/hypervisor.nix
        ../modules/service-machines.nix
        ../modules/busybox-guests.nix
        ../modules/busybox-host-kernel.nix
        ../modules/passthrough.nix
        ../modules/vm-call.nix
        ../modules/network-machine.nix
      ];
      # As service-machines.nix has it: nothing here draws.
      nixpkgs.overlays = [
        (
          final: prev:
          removeAttrs (import ../pkgs final prev) [
            "gtk3"
            "gtk4"
            "qt5"
            "qt6"
          ]
        )
      ];

      losos.adblock.lists = lib.mkForce [ ];

      boot.kernelParams = [
        "intel_iommu=on"
        "iommu=pt"
      ];
      # As on a PC, so that no card has a name the machine's has too.
      networking.usePredictableInterfaceNames = lib.mkForce true;

      # The person who opens Settings.
      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "networkmanager" ];
      };

      virtualisation = {
        cores = 4;
        memorySize = 3072;
        diskSize = 4096;
        # The driver's own cards are virtio.
        vlans = [ ];
        qemu.networkingOptions = lib.mkForce [ ];
        qemu.options = [
          "-machine q35,kernel-irqchip=split"
          "-device intel-iommu,intremap=on,caching-mode=on"
          "-device pcie-root-port,id=first,chassis=1,slot=1"
          "-device pcie-root-port,id=second,chassis=2,slot=2"
          ''-netdev vde,id=first,sock="$QEMU_VDE_SOCKET_1"''
          ''-netdev vde,id=second,sock="$QEMU_VDE_SOCKET_1"''
          "-device e1000e,netdev=first,bus=first,mac=52:54:00:aa:00:01"
        ];
      };
      environment.systemPackages = [ pkgs.curl ];
    };

  testScript = ''
    def cards(state="connected"):
        """The network cards alice's nmcli lists in that state."""
        listed = host.succeed("su -l alice -c 'nmcli -t -f DEVICE,TYPE,STATE device'")
        rows = [row.split(":") for row in listed.splitlines()]
        return [row[0] for row in rows if row[1:] == ["ethernet", state]]

    def wait_for_cards(number, timeout=900):
        with host.nested(f"waiting for {number} connected cards"):
            retry(lambda _: len(cards()) == number, timeout)

    start_all()
    lan.wait_for_unit("web.service")
    host.wait_for_unit("losos-service-machine-sys-net.service", timeout=600)

    with subtest("the card is the network machine's, and nmcli lists it"):
        given = host.succeed("cat /run/losos-service-machines/sys-net/devices").split()
        assert len(given) == 1, given
        assert host.succeed(f"readlink /sys/bus/pci/devices/{given[0]}/driver").strip().endswith("/vfio-pci")
        host.fail("ls -d /sys/class/net/*/device")
        host.wait_until_succeeds("ping -c1 -W2 10.139.0.1", timeout=1800)
        # It answers a ping before its NetworkManager can be asked.
        host.wait_until_succeeds("su -l alice -c 'nmcli -t -f STATE general'", timeout=900)
        wait_for_cards(1)
        assert host.succeed("nmcli -t -f STATE general").strip() == "connected"
        host.wait_until_succeeds("curl -fsS --max-time 10 http://web.lan/ | grep -q 'hello from the LAN'", timeout=300)

    with subtest("a second one, plugged in while the PC runs, is listed beside it"):
        (first,) = cards()
        host.send_monitor_command("device_add e1000e,netdev=second,bus=second,id=late,mac=52:54:00:aa:00:02")
        wait_for_cards(2)
        (second,) = set(cards()) - {first}
        host.succeed(f"test -e /sys/class/net/{second}/device")
        host.succeed("curl -fsS --max-time 10 http://web.lan/ | grep -q 'hello from the LAN'")

    with subtest("each is turned off and on where it is"):
        for card in (first, second):
            host.succeed(f"nmcli device disconnect {card}")
            assert card in cards("disconnected"), card
            host.succeed(f"nmcli device connect {card}")
            wait_for_cards(2)

    with subtest("and it goes from the list with the card"):
        host.send_monitor_command("device_del late")
        wait_for_cards(1)
        assert cards() == [first]
  '';
}
