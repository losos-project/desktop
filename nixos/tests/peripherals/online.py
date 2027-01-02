# The script of ../peripherals-online.nix, after driving.nix's `plug`,
# `unplug`, `wait` and the rest.

on = "0000:00:0f.0"
online = "losos-service-machine-sys-usb-online.service"
lazy = "losos-service-machine-sys-usb.service"


def adapters(ds):
    return [d for d in ds if d["route"] == "other" and d["attached"]]


def given(name):
    return machine.succeed(f"cat /run/losos-service-machines/{name}/devices").split()


def crash(unit):
    """Kills the machine, and waits for the router to have started it again."""
    pid = f"systemctl show -P MainPID {unit}"
    before = machine.succeed(pid).strip()
    machine.succeed(f"systemctl kill -s KILL {unit}")
    machine.wait_until_succeeds(
        f"systemctl is-active {unit} && [ $({pid}) != {before} ]", timeout=300
    )


machine.wait_for_unit("losos-peripherals.service")

with subtest("the controller in use is sys-usb-online's, and the empty one sys-usb's"):
    assert given("sys-usb-online") == [on], given("sys-usb-online")
    assert given("sys-usb") == [pt], given("sys-usb")
    assert controller_driver(on) == "vfio-pci", controller_driver(on)
    assert controller_driver() == "xhci_hcd", controller_driver()
    machine.wait_for_unit(online)
    wait(adapters, "the adapter in its machine")
    machine.fail(f"systemctl is-active {lazy}")
    show("adapter-online")

with subtest("sys-usb killed leaves the adapter where it is"):
    before = adapters(devices())[0]["machine"]
    stick = plug("usb-storage")
    wait(routed("sys-files"), "the stick in the files machine")
    crash(lazy)
    wait(routed("sys-files"), "the stick after sys-usb came back")
    assert adapters(devices())[0]["machine"] == before, devices()
    machine.succeed(f"systemctl is-active {online}")

with subtest("with nothing plugged in, sys-usb stops and sys-usb-online does not"):
    unplug(stick)
    unplug("adapter")
    wait(nothing_plugged, "both to go")
    sys_usb_stopped()
    # It has nothing that hears a power button, so nobody waits for one.
    machine.fail(f"journalctl -b -u {lazy} --grep='has not shut down'")
    machine.sleep(70)
    machine.succeed(f"systemctl is-active {online}")
    assert controller_driver(on) == "vfio-pci", controller_driver(on)

with subtest("sys-usb-online comes back by itself, and a device in it too"):
    plug("usb-serial", controller="on", chardev="line", **{"always-plugged": "on"})
    wait(adapters, "the adapter plugged in again")
    crash(online)
    wait(adapters, "the adapter after sys-usb-online came back")

print(machine.succeed("journalctl -u losos-peripherals.service --no-pager | tail -200"))
