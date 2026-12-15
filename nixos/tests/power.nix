# Saving power on battery (power.nix, docs/battery.md). A VM has no battery
# to unplug, so what is checked is what a boot on battery would run: the
# unit is skipped on a machine with nothing to ask, its command line takes
# the machine through `battery` and back through `ac`, and everything
# powertop and the voltage steps change in /sys is back the way it was.
# The voltages themselves are written to a fake MSR in losos-power's own
# tests; a VM has no CPU to undervolt, and the program leaves one alone.
{ lib, ... }:

{
  name = "losos-desktop-power";

  # losos-power from the OS's overlay: the derivation the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/power.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      # ryzen_smu is a kernel module for the image's kernel; this machine
      # boots the test driver's own.
      losos.power.undervolt.amd.curveOffset = null;
    };

  testScript = ''
    # What powertop touches that a file can say, in one text.
    snapshot = (
        "grep -r . /sys/bus/*/devices/*/power/control "
        "/sys/class/scsi_host/*/link_power_management_policy "
        "/proc/sys/kernel/nmi_watchdog /proc/sys/vm/dirty_writeback_centisecs "
        "/sys/module/pcie_aspm/parameters/policy 2>/dev/null | sort"
    )

    machine.wait_for_unit("multi-user.target")

    with subtest("a machine with no supply to unplug does not run it"):
        machine.succeed("test \"$(systemctl show -p ConditionResult --value losos-power.service)\" = no")
        machine.succeed("test \"$(losos-power status)\" = ac")

    with subtest("the charger rules are valid udev"):
        machine.succeed("udevadm verify /etc/udev/rules.d/99-local.rules")
        machine.succeed("grep -q 'stop losos-power.service' /etc/udev/rules.d/99-local.rules")
        machine.succeed("grep -q 'SYSTEMD_WANTS.*losos-power.service' /etc/udev/rules.d/99-local.rules")

    with subtest("battery changes settings and AC puts every one back"):
        before = machine.succeed(snapshot)
        command = machine.succeed("systemctl cat losos-power.service | sed -n 's/^ExecStart=//p'").strip()
        assert "--powertop" in command and "--aspm" in command, command
        machine.succeed(command)
        machine.succeed("test \"$(losos-power status)\" = battery")
        during = machine.succeed(snapshot)
        print("changed on battery:\n" + "".join(
            l + "\n" for l in set(during.splitlines()) ^ set(before.splitlines())
        ))
        # A second event changes nothing and forgets nothing.
        machine.succeed(command)
        machine.succeed("losos-power ac")
        machine.succeed("test \"$(losos-power status)\" = ac")
        after = machine.succeed(snapshot)
        assert after == before, "AC left something changed:\n" + "".join(
            l + "\n" for l in set(after.splitlines()) ^ set(before.splitlines())
        )
  '';
}
