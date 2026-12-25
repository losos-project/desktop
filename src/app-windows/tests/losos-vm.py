#!/usr/bin/env python3
"""LosOS Desktop booted in a VM on this Mac, with this Mac's apps as its
windows: what losos-vm.sh runs on GitHub's Macs, after it has started
macos-app-server here.

The VM is the released image under QEMU. Its root shell on the second
serial port sets things up, and the person's part is played over QMP:
keys typed and clicks made into the VM's screen, and pictures of that
screen kept. The VM reaches this Mac's server as 10.0.2.2, QEMU's address
for the machine it runs on, the way a LosOS host reaches its macOS
machine over the network.

    losos-vm.py --image RAW --version VERSION --bundle TAR --token FILE
                --server-log FILE --out DIR --work DIR [--accel hvf,tcg]
                [--only-boot]

Everything it saw lands in OUT: each step's picture of the VM's screen,
the Mac's screen beside it, the serial log, the client's log, and
steps.json with what passed.
"""

import argparse
import os
import shutil
import sys

from losos_vm.boot import boot, limine
from losos_vm.client import serve, start_client
from losos_vm.machine import Machine
from losos_vm.run import Run
from losos_vm.scenes import scenes
from losos_vm.signin import sign_in


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--image", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--bundle")
    parser.add_argument("--token")
    parser.add_argument("--server-log")
    parser.add_argument("--out", required=True)
    parser.add_argument("--work", required=True, help="where the VM's disk goes")
    parser.add_argument("--accel", default="tcg")
    parser.add_argument("--cpus", type=int, default=os.cpu_count())
    parser.add_argument("--memory", type=int, default=6144)
    parser.add_argument("--only-boot", action="store_true")
    args = parser.parse_args()

    os.makedirs(args.out, exist_ok=True)
    work = args.work
    os.makedirs(work, exist_ok=True)
    machine = Machine(work)
    run = Run(machine, args.out, args.server_log)
    if args.bundle:
        files = os.path.join(work, "files")
        os.makedirs(files, exist_ok=True)
        shutil.copy(args.bundle, os.path.join(files, "bundle.tar"))
        serve(files)

    qemu = boot(args, machine)
    ok = False
    try:
        if limine(args, machine, run) and sign_in(machine, run):
            if args.only_boot:
                ok = True
            elif start_client(machine, run, args.token):
                run.picture("02-apps-listed")
                ok = scenes(machine, run)
        else:
            run.picture("00-stuck")
    finally:
        if machine.shell is not None:
            with open(os.path.join(args.out, "client.log"), "w") as f:
                f.write(run.client_log())
        qemu.terminate()
        shutil.copy(machine.path("serial.log"), os.path.join(args.out, "serial.log"))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
