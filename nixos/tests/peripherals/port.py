# Part of peripherals.nix's test script, which has `machine`, `plug`,
# `unplug`, `wait` and the rest.


# With sys-usb stopped its controller is the host's, and so is a keyboard
# plugged into it. The machine for a printer does not start meanwhile, so the
# router is stuck on it when the keyboard goes and a sound card takes its port. (Not
# a stick: QEMU would plug that into the USB 3 side of the same port.)
def a_port_waits_for_a_busy_router():
    keyboard = "grep -q 'QEMU USB Keyboard' /proc/bus/input/devices"
    held = plug("usb-kbd", port=4)
    machine.wait_until_succeeds(keyboard, timeout=300)
    assert controller_driver() == "xhci_hcd", controller_driver()

    slow = "/run/systemd/system/losos-disposable-printer@.service.d"
    machine.succeed(
        "modprobe dummy_hcd",
        f"mkdir -p {slow}",
        f"printf '[Service]\\nTimeoutStartSec=infinity\\nExecStartPre=/bin/sh -c \"while [ -e /run/hold ]; do sleep 1; done\"\\n' > {slow}/slow.conf",
        "touch /run/hold",
        "systemctl daemon-reload",
        "modprobe g_printer",
    )
    stuck = "pgrep -f '[s]ystemctl start losos-disposable-printer'"
    machine.wait_until_succeeds(stuck, timeout=60)

    unplug(held)
    machine.wait_until_fails(keyboard, timeout=60)
    card = plug("usb-audio", port=4, audiodev="snd")
    there = "grep -l 46f4 /sys/bus/usb/devices/*/idVendor"
    machine.wait_until_succeeds(there, timeout=60)
    machine.sleep(10)
    # There, in no configuration, and so with no driver of the host's.
    value = machine.succeed(f"cat $(dirname $({there}))/bConfigurationValue")
    assert value.strip() == "", value
    machine.succeed(stuck)

    machine.succeed("rm /run/hold")
    sound = lambda ds: any(d["route"] == "audio" and d["attached"] for d in ds)
    wait(sound, "the sound card, once the printer's machine starts")
    machine.succeed("rmmod g_printer dummy_hcd")
    unplug(card)
    wait(nothing_plugged, "the sound card to go")
    sys_usb_stopped()
    machine.succeed(f"rm -r {slow}", "systemctl daemon-reload")
