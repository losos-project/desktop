# The network and files machines under load (network-machine.nix,
# files-machine.nix, docs/network-machine.md, docs/files-machine.md).
#
# The host here has no IOMMU, so it keeps its network card and the network
# machine reaches the LAN through it (losos-wan0), which is the topology a
# PC without one runs: the host's own connections still all go through the
# machine, its ad blocker and its firewall. Then, over and over and many at
# once: web requests and downloads, checked byte for byte; DNS queries,
# blocked and not; nmcli through losos-vm-call; schizo mode switched on,
# which with no Tor gateway here must cut the host off, and off again; and
# the machine's QEMU killed in the middle of all that, which the host must
# start again by itself. The files machine is given a USB drive, mounts it,
# and the host mounts it for the person at the screen: files are copied in
# and out and checked, the drive ejected and given back, several at once,
# and the machine powers itself off once nothing is plugged in.
#
# Only the host's modules, not the whole image. The machines run under
# TCG: the test VM's KVM modules are kept out, as in machines.nix.
{ lib, ... }:

{
  name = "losos-desktop-service-machines";

  node.pkgsReadOnly = false;

  nodes.lan = import ./service-machines/lan.nix;

  nodes.host =
    { pkgs, ... }:
    {
      imports = [
        ./dhcp-only.nix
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
        ../modules/files-machine.nix
      ];
      # The OS's overlay without its patched GTK and Qt, which nothing here
      # draws with and which would only be built again for the test.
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

      losos.adblock.lists = lib.mkForce [ "/etc/losos-adblock/test-list" ];
      environment.etc."losos-adblock/test-list".text = "||ads.example^\n";

      losos.machines.files.idle = 30;

      # The drives the test plugs into the files machine, for its QEMU to open.
      systemd.tmpfiles.rules = [ "d /var/lib/sticks 0755 losos-vm-sys-files root -" ];
      systemd.services.losos-service-machine-sys-files.serviceConfig.ReadWritePaths = [
        "/var/lib/sticks"
      ];

      # The person at the screen, whose drives the files machine's are.
      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "networkmanager" ];
      };
      services.getty.autologinUser = "alice";

      virtualisation = {
        cores = 4;
        memorySize = 3072;
        diskSize = 4096;
      };

      environment.systemPackages = [
        pkgs.dnsutils
        pkgs.curl
        pkgs.dosfstools
        pkgs.mtools
        pkgs.socat
      ];
    };

  testScript = lib.concatStringsSep "\n" [
    (import ./service-machines/reached.nix)
    ''
      import time

      net = "losos-service-machine-sys-net.service"

      # What the machines and the host were doing, for a failure's log.
      def diagnose():
          for name in ("sys-net", "sys-files"):
              print(host.execute(f"journalctl -b --no-pager -n 200 -u losos-service-machine-{name}")[1])
          print(host.execute("ls /run/losos-machines; ip -br addr; ip route; ip rule; bridge link")[1])
          print(host.execute("journalctl -b --no-pager -n 80 -u losos-network-links -u losos-passthrough-sys-net")[1])

      import contextlib

      @contextlib.contextmanager
      def step(name):
          with subtest(name):
              try:
                  yield
              except Exception:
                  diagnose()
                  raise

      start_all()
      lan.wait_for_unit("web.service")

      with step("the network machine starts and the host goes out through it"):
          host.wait_for_unit(net, timeout=600)
          # Its link to the host is up once losos-netd has named and
          # addressed it; under emulation the machine takes a while to boot.
          host.wait_until_succeeds("ping -c1 -W2 10.139.0.1", timeout=900)
          host.succeed("ip route show default | grep -q 10.139.0.1")
          host.wait_until_succeeds("curl -fsS --max-time 10 http://web.lan/ | grep -q 'hello from the LAN'", timeout=300)
          # DNS is the machine's forwarder, and it blocks.
          host.succeed("dig +short @10.139.0.1 web.lan | grep -q 192.168.1")
          host.succeed("losos-adblock update || true")
          host.wait_until_succeeds("test \"$(dig +short @10.139.0.1 ads.example)\" = 0.0.0.0", timeout=120)

      with step("the network reaches the host where LosOS Connect waits, and nowhere else"):
          card = host.succeed("ip -4 route show table 100 | grep -o 'src 192[0-9.]*' | head -n1 | cut -d' ' -f2").strip()
          reaches_only_moving(lan, card)

      with step("many connections and downloads at once"):
          want = lan.succeed("cat /srv/big.sha256").strip()
          host.succeed(
              "seq 1 400 | xargs -P 32 -I{} curl -fsS --max-time 60 -o /dev/null http://web.lan/?{}"
          )
          sums = host.succeed(
              "seq 1 6 | xargs -P 6 -I{} sh -c 'curl -fsS --max-time 600 http://web.lan/big | sha256sum | cut -d\" \" -f1'"
          ).split()
          assert sums == [want] * 6, sums

      with step("a DNS flood through the ad blocker"):
          failed = host.succeed(
              "seq 1 2000 | xargs -P 32 -I{} sh -c 'dig +short +tries=1 +time=5 @10.139.0.1 q{}.web.lan >/dev/null || echo x' | wc -l"
          ).strip()
          assert int(failed) <= 20, f"{failed} of 2000 queries failed"
          host.succeed("dig +short @10.139.0.1 web.lan | grep -q 192.168.1")

      with step("nmcli through losos-vm-call, many at once"):
          out = host.succeed("losos-vm-call call nmcli -t -f STATE general")
          assert out.strip() in ("connected", "disconnected", "connecting"), out
          host.succeed("seq 1 200 | xargs -P 8 -I{} losos-vm-call call nmcli -t -f DEVICE,TYPE,STATE device >/dev/null")
          # Someone who is not allowed is refused by the relay.
          host.fail("su -s /bin/sh nobody -c 'losos-vm-call call nmcli general'")

      with step("schizo mode with no Tor gateway cuts the host off, and comes back"):
          for _ in range(5):
              host.succeed("touch /run/losos-net/schizo")
              # Not applied: the gateway's link is not here, and says so.
              host.fail("losos-vm-call call net-apply")
              host.wait_until_fails("curl -fsS --max-time 5 http://web.lan/", timeout=60)
              host.succeed("rm /run/losos-net/schizo")
              host.succeed("losos-vm-call call net-apply")
              host.wait_until_succeeds("curl -fsS --max-time 5 http://web.lan/", timeout=60)

      with step("the network machine killed mid-download comes back by itself"):
          host.succeed("curl -s --max-time 600 -o /tmp/cut http://web.lan/big >/dev/null 2>&1 &")
          time.sleep(2)
          host.succeed(f"systemctl kill -s KILL {net}")
          host.wait_until_succeeds(f"test \"$(systemctl show -P NRestarts {net})\" = 1", timeout=60)
          host.wait_for_unit(net)
          host.wait_until_succeeds("curl -fsS --max-time 10 http://web.lan/", timeout=900)
          got = host.succeed("curl -fsS --max-time 600 http://web.lan/big | sha256sum | cut -d' ' -f1").strip()
          assert got == want, got
    ''
    (import ./service-machines/files.nix)
    ''
      with step("the network machine is there again at the next start"):
          host.shutdown()
          host.wait_for_unit(net, timeout=900)
          host.wait_until_succeeds("curl -fsS --max-time 10 http://web.lan/", timeout=900)
    ''
  ];
}
