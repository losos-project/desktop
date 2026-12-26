"""Booting the image under QEMU, past Limine's menu."""

import json
import os
import re
import shutil
import subprocess
import time

from losos_vm import log
from losos_vm.screen import HEIGHT, WIDTH

# The person made on first boot, from a credential homed reads
# (`home.create.*`), so no one has to type through first-boot setup.
USER = "matus"
PASSWORD = "losos"
USER_RECORD = {
    "userName": USER,
    "realName": "Matus",
    "memberOf": ["wheel"],
    "storage": "luks",
    "enforcePasswordPolicy": False,
    "secret": {"password": [PASSWORD]},
    "privileged": {
        # openssl passwd -6 -salt 0AuhuTHNXF5n0WdY losos
        "hashedPassword": [
            "$6$0AuhuTHNXF5n0WdY$rLlChxlz02BKw192B5yGaUbTD8OSWX5z/eUZLi5dcpNPt0oAssT/rMu/EKrVz4UkZW04E0mpOPRbM3fMejV3M."
        ]
    },
}


def boot(args, machine):
    m = machine.path
    # First boot needs about 45 GiB; with less it ends in emergency mode.
    subprocess.run(
        ["qemu-img", "create", "-q", "-f", "qcow2", "-b", os.path.abspath(args.image),
         "-F", "raw", m("vm.qcow2"), "64G"],
        check=True,
    )
    with open(m("user.json"), "w") as f:
        json.dump(USER_RECORD, f)
    os.makedirs(m("tpm"), exist_ok=True)
    tpm = shutil.which("swtpm") and subprocess.run([
        "swtpm", "socket", "--tpmstate", f"dir={m('tpm')}",
        "--ctrl", f"type=unixio,path={m('tpm.sock')}", "--tpm2", "--daemon",
    ]).returncode == 0
    time.sleep(1)
    open(m("serial.log"), "w").close()
    command = [
        "qemu-system-x86_64", "-machine", "q35", "-cpu", "max",
        "-smp", str(args.cpus), "-m", str(args.memory),
    ]
    for accel in args.accel.split(","):
        command += ["-accel", accel]
    command += [
        "-drive", f"file={m('vm.qcow2')},format=qcow2,if=virtio",
        "-device", "qemu-xhci", "-device", "usb-tablet",
        "-device", f"virtio-vga,xres={WIDTH},yres={HEIGHT}", "-display", "none",
        "-fw_cfg", f"name=opt/io.systemd.credentials/home.create.{USER},file={m('user.json')}",
        "-chardev", f"file,id=s0,path={m('serial.log')}", "-serial", "chardev:s0",
        "-chardev", f"socket,id=s1,path={m('shell.sock')},server=on,wait=off",
        "-serial", "chardev:s1",
        "-qmp", f"unix:{m('qmp.sock')},server,nowait",
        "-nic", "user,model=virtio-net-pci",
    ]
    if tpm:
        command += [
            "-chardev", f"socket,id=chrtpm,path={m('tpm.sock')}",
            "-tpmdev", "emulator,id=tpm0,chardev=chrtpm", "-device", "tpm-tis,tpmdev=tpm0",
        ]
    else:
        log("no swtpm: booting without a TPM")
    log(" ".join(command))
    qemu = subprocess.Popen(command, stdout=open(m("qemu.log"), "w"), stderr=subprocess.STDOUT)
    for _ in range(100):
        if os.path.exists(m("qmp.sock")):
            break
        time.sleep(0.1)
    return qemu


def limine(args, machine, run):
    """Stops Limine's countdown and boots the image's entry with a root
    shell on the second serial port that the rest is driven from.

    The VM is SeaBIOS, so the entry is Limine's linux protocol. Its
    command line is the UKI's, and this appends the serial console and
    the debug shell. The editor opens on the comment line; four lines
    down is cmdline (comment, protocol, path, module_path).
    """
    if not run.step("Limine menu", machine.wait_serial("Booting automatically", 600)):
        return False
    # The key that stops the countdown is consumed, and is not a menu key.
    machine.key("up", every=0.5)
    machine.key("e", every=1)
    if not run.step("Limine editor", machine.wait_serial("Discard and Exit", 120)):
        return False
    machine.key("down", "down", "down", "down", "end", every=0.4)
    # No libvirt, so none of the image's own machines. The image finds KVM
    # on the emulated CPU, and starting one there crashed its kernel.
    extra = " systemd.mask=libvirtd.service console=ttyS0 systemd.debug_shell=ttyS1"
    for attempt in range(3):
        since = len(machine.serial())
        machine.type(extra, every=0.08)
        end = time.time() + 8
        echo = ""
        while time.time() < end:
            echo = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]|[\r\n]", "", machine.serial()[since:])
            if "systemd.debug_shell=ttyS1" in echo:
                break
            time.sleep(0.2)
        if "systemd.debug_shell=ttyS1" in echo:
            break
        log(f"Limine echoed {echo[-80:]!r} for the debug shell, typing it again")
    else:
        return run.step("Limine editor accepted the debug shell", False, echo[-200:])
    machine.key("f10", every=1)
    log(f"booting {args.version} from Limine")
    return True
