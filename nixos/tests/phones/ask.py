# Asks derisk-connect one thing, as Settings' Phones page does (../phones.nix).
import os
import socket
import sys

with socket.socket(socket.AF_UNIX) as service:
    service.connect(os.environ["XDG_RUNTIME_DIR"] + "/derisk/connect.sock")
    service.sendall(sys.argv[1].encode() + b"\n")
    print(service.makefile().readline().strip())
