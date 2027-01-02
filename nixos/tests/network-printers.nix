# Printers on the network of a PC with an IOMMU, which is most PCs: the network
# card is the network machine's, so the host hears a printer only if losos-netd
# passes mDNS on, and prints only if the machine routes to it
# (docs/network-machine.md, docs/peripherals.md). ./printers.nix has the rest,
# with the card on the host. And the other way round: another computer finds the
# host by its name, at an address where LosOS Connect is reached.
{ lib, ... }:

{
  name = "losos-desktop-network-printers";

  node.pkgsReadOnly = false;

  nodes.lan = import ./service-machines/lan.nix;

  nodes.office = ./printers/office.nix;

  nodes.host = {
    imports = [
      ./network-cards/host.nix
      ../modules/avahi.nix
      ../modules/peripherals-printers.nix
    ];
  };

  testScript = lib.concatStringsSep "\n" [
    (import ./service-machines/reached.nix)
    ''
      start_all()
      office.wait_for_unit("machine-queue.service", timeout=600)
      host.wait_for_unit("losos-service-machine-sys-net.service", timeout=600)

      with subtest("the host is on the network only through the network machine"):
          host.fail("ls -d /sys/class/net/*/device")
          host.wait_until_succeeds("ping -c1 -W2 10.139.0.1", timeout=1800)
          host.wait_until_succeeds("curl -fsS --max-time 10 http://web.lan/ | grep 'hello from the LAN'", timeout=900)

      with subtest("print dialogs list the network's printer, though nobody added it"):
          host.wait_until_succeeds("su - alice -c 'lpstat -e' | grep -x Office", timeout=300)
          host.fail("lpstat -v | grep Office")

      with subtest("its address is one that the host reaches, which GTK's dialog tries first"):
          avahi = "busctl --system -- call org.freedesktop.Avahi / org.freedesktop.Avahi.Server"
          found = host.succeed(f"su - alice -c '{avahi} ResolveService iisssiu -1 -1 Office _ipp._tcp local -1 0'")
          address = office.succeed("ip -4 -o addr show eth1 | grep -o 'inet [0-9.]*' | cut -d' ' -f2").strip()
          assert f'"{address}" 8631' in found, found
          host.succeed(f"curl -sS --max-time 20 -o /dev/null http://{address}:8631/")

      with subtest("it prints"):
          host.succeed("su - alice -c 'lp -d Office -t unadded /etc/os-release'")
          office.wait_until_succeeds("ls /var/lib/office | grep unadded", timeout=300)

      with subtest("another computer finds the host, and reaches it where LosOS Connect waits"):
          office.wait_until_succeeds("avahi-resolve-host-name -4 host.local", timeout=300)
          address = office.succeed("avahi-resolve-host-name -4 host.local | cut -f2").strip()
          assert address.startswith("192.168.1."), address
          reaches_only_moving(office, address)
    ''
  ];
}
