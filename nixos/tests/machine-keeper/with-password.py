"""Runs a command that polkit asks a password for, and types it: polkit's own
agent for terminals asks for it as the desktop's would in a window."""

import os
import pty
import sys
import termios
import time

password, command = sys.argv[1], sys.argv[2:]
pid, terminal = pty.fork()
if pid == 0:
    # For this process, whose subject is its connection to the bus.
    ready, told = os.pipe()
    os.set_inheritable(told, True)
    agent = ["pkttyagent", "--process", str(os.getpid()), "--notify-fd", str(told)]
    if os.fork() == 0:
        os.execvp(agent[0], agent)
    os.close(told)
    os.read(ready, 1)
    os.execvp(command[0], command)
said = b""
typed = False
while True:
    try:
        piece = os.read(terminal, 1024)
    except OSError:
        break
    if not piece:
        break
    said += piece
    sys.stdout.write(piece.decode(errors="replace"))
    if not typed and b"assword:" in said:
        # The agent asks first, then turns the echo off, which throws away
        # whatever was typed until then.
        while termios.tcgetattr(terminal)[3] & termios.ECHO:
            time.sleep(0.05)
        os.write(terminal, password.encode() + b"\n")
        typed = True
_, status = os.waitpid(pid, 0)
sys.exit(os.waitstatus_to_exitcode(status))
