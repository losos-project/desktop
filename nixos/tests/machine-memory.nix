# A machine that still runs when the PC shuts down (libvirt.nix): its memory
# is never written to disk, and it is started again with the PC.
#
# The machine has no disk, so its firmware waits for one for ever and does not
# listen when asked to shut down: the case that has to run out of time.
{
  name = "losos-desktop-machine-memory";

  nodes.host =
    { pkgs, ... }:
    {
      imports = [ ../modules/libvirt.nix ];
      virtualisation.memorySize = 2048;
      environment.etc."deaf.xml".source = pkgs.writeText "deaf.xml" ''
        <domain type='qemu'>
          <name>deaf</name>
          <memory unit='MiB'>64</memory>
          <os><type arch='x86_64' machine='q35'>hvm</type></os>
          <features><acpi/></features>
        </domain>
      '';
    };

  testScript = ''
    host.wait_for_unit("libvirt-defaults.service")
    host.wait_for_unit("libvirt-guests.service")
    host.succeed("virsh -q define /etc/deaf.xml && virsh -q start deaf")

    host.shutdown()
    host.start()
    host.wait_for_unit("libvirtd.service")

    with subtest("it was asked to shut down, and its memory not saved"):
        journal = host.succeed("journalctl -b -1 --no-pager -u libvirt-guests.service")
        assert "Starting shutdown on guest: deaf" in journal, journal
        assert "Suspending" not in journal, journal
        host.succeed("test -z \"$(ls -A /var/lib/libvirt/qemu/save)\"")

    with subtest("it is started again, from the beginning"):
        host.wait_until_succeeds("virsh -q domstate deaf | grep -qx running")
        journal = host.succeed("journalctl -b --no-pager -u libvirt-guests.service")
        assert "Resuming guest deaf" in journal, journal
  '';
}
