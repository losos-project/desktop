# Network cards on a PC with an IOMMU (network-machine.nix, losos-nmcli.sh,
# docs/network-machine.md): the network machine is given the card the PC starts
# with, and `nmcli`, which Settings' Network page asks, lists that one. A card
# plugged in while the PC runs stays on the host, and is listed beside it.
{ ... }:

{
  name = "losos-desktop-network-cards";

  node.pkgsReadOnly = false;

  nodes.lan = import ./service-machines/lan.nix;

  nodes.host = ./network-cards/host.nix;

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
            with host.nested(f"waiting until {card} is off"):
                retry(lambda _: card in cards("disconnected"), 60)
            host.succeed(f"nmcli device connect {card}")
            wait_for_cards(2)

    with subtest("and it goes from the list with the card"):
        host.send_monitor_command("device_del late")
        wait_for_cards(1)
        assert cards() == [first]
  '';
}
