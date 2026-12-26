# What keeps the network machine in schizo mode (schizo-hold.nix), with
# libvirt and its networks real and the machines stand-ins (vpn-host.nix): the
# file that tells it the mode is there before it starts, stays while the
# host's other units stop and start again, and goes only with `losos-schizo
# off`. What losos-netd does by that file is tunnel-guard.nix's.
{
  name = "losos-desktop-schizo-hold";

  node.pkgsReadOnly = false;

  nodes.host =
    { lib, ... }:
    {
      imports = [
        ./vpn-host.nix
        ../modules/schizo.nix
      ];
      # What the real one would find in its share as it starts.
      systemd.services.losos-service-machine-sys-net.preStart = "cp /run/losos-net/schizo /run/sys-net-was-told || true";
      systemd.services.losos-service-machine-losos-tor-gateway = {
        script = lib.mkForce "true";
        preStop = lib.mkForce "true";
      };
      systemd.services.losos-service-machine-losos-tor-gateway-watch.enable = false;
    };

  testScript = ''
    held = "/run/losos-net/schizo"
    net = "losos-service-machine-sys-net.service"

    def on():
        host.succeed("losos-schizo on")
        host.succeed(f"test -e {held}", "systemctl is-active losos-net-schizo.service")

    def off():
        host.succeed("losos-schizo off")
        host.fail(f"test -e {held}", "systemctl is-active losos-net-schizo.service")

    host.start()
    host.wait_for_unit("multi-user.target")
    host.wait_for_unit(net)

    with subtest("off, the network machine is told nothing"):
        host.fail(f"test -e {held}")
        host.fail("test -e /run/sys-net-was-told")

    with subtest("on, it is told until the mode is turned off, whatever else stops"):
        on()
        host.succeed(
            "systemd-run --unit=eyes sh -c"
            f" 'while :; do [ -e {held} ] || touch /run/let-go; done'"
        )
        host.succeed("systemctl stop libvirt-defaults.service")
        host.fail("systemctl is-active losos-net-schizo.service")
        host.succeed(f"systemctl is-active {net}")
        # Another `on` starts again what stopped.
        on()
        host.succeed(f"systemctl restart {net}")
        host.succeed("test -e /run/sys-net-was-told")
        host.succeed("systemctl restart libvirtd.service")
        on()
        host.succeed("systemctl is-active eyes.service")
        host.fail("test -e /run/let-go")
        host.succeed("systemctl stop eyes.service")

    with subtest("off, and on, and off when its units had been stopped by hand"):
        off()
        on()
        host.succeed("systemctl stop losos-schizo.target")
        host.succeed(f"test -e {held}")
        off()

    with subtest("after a reboot it is told before it starts"):
        on()
        host.shutdown()
        host.start()
        host.wait_for_unit(net)
        host.succeed("test -e /run/sys-net-was-told")
        host.wait_for_unit("losos-net-schizo.service")
        off()
  '';
}
