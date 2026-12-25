# Stands in for the desktop's waypipe client of a machine: takes one
# connection on the socket in the first argument, and writes what comes in
# to the file in the second.
import os, socket, sys
os.makedirs(os.path.dirname(sys.argv[1]), exist_ok=True)
listener = socket.socket(socket.AF_UNIX)
listener.bind(sys.argv[1])
listener.listen()
connection, _ = listener.accept()
with open(sys.argv[2], "wb") as window:
    window.write(connection.recv(4096))
