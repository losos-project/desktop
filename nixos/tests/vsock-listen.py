# Waits for one vsock connection to the port in the second argument, and
# writes the address it came from to the file in the first.
import socket, sys
listener = socket.socket(socket.AF_VSOCK, socket.SOCK_STREAM)
listener.bind((socket.VMADDR_CID_ANY, int(sys.argv[2])))
listener.listen()
connection, (cid, port) = listener.accept()
with open(sys.argv[1], "w") as peer:
    peer.write(str(cid))
