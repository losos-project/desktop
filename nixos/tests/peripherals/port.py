# Part of peripherals.nix's test script, which has `machine`, `plug`,
# `unplug`, `wait` and the rest.


# With sys-usb stopped its controller is the host's, and so is a keyboard
# plugged into it. libvirt does not answer meanwhile, so the router is stuck
# on a printer when the keyboard goes and a sound card takes its port. (Not
# a stick: QEMU would plug that into the USB 3 side of the same port.)
def a_port_waits_for_a_busy_router():
    keyboard = "grep -q 'QEMU USB Keyboard' /proc/bus/input/devices"
    # The router waits for libvirt's answer.
    router = "$(systemctl show -P MainPID losos-peripherals.service)"
    busy = f"grep unix_stream /proc/{router}/wchan"
    held = plug("usb-kbd", port=4)
    machine.wait_until_succeeds(keyboard, timeout=300)
    assert controller_driver() == "xhci_hcd", controller_driver()

    machine.succeed("modprobe dummy_hcd", f"{virsh} list")
    machine.succeed("systemctl kill --signal=STOP --kill-whom=main libvirtd.service")
    machine.succeed("modprobe g_printer")
    machine.wait_until_succeeds(busy, timeout=60)

    unplug(held)
    machine.wait_until_fails(keyboard, timeout=60)
    card = plug("usb-audio", port=4, audiodev="snd")
    there = "grep -l 46f4 /sys/bus/usb/devices/*/idVendor"
    machine.wait_until_succeeds(there, timeout=60)
    machine.sleep(10)
    # There, in no configuration, and so with no driver of the host's.
    value = machine.succeed(f"cat $(dirname $({there}))/bConfigurationValue")
    assert value.strip() == "", value
    machine.succeed(busy)

    machine.succeed("systemctl kill --signal=CONT --kill-whom=main libvirtd.service")
    sound = lambda ds: any(d["route"] == "audio" and d["attached"] for d in ds)
    wait(sound, "the sound card, once libvirt answers")
    machine.succeed("rmmod g_printer dummy_hcd")
    unplug(card)
    wait(nothing_plugged, "the sound card to go")
    sys_usb_stopped()
