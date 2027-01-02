"""A phone with LosOS Connect, as far as the computer can tell (../phones.nix).

It waits for the computer to call, as an iPhone does, and speaks version 8 of
KDE Connect's protocol over TLS 1.2. What it is sent is printed. A line in
/run/phone/do makes it send something.
"""

import hashlib
import json
import os
import socket
import ssl
import subprocess
import sys
import threading
import time

ID, PORT = sys.argv[1], int(sys.argv[2])
FOLDER = os.environ["RUNTIME_DIRECTORY"]
KEY, CERTIFICATE, DO = (f"{FOLDER}/{name}" for name in ("key", "certificate", "do"))
FILE = b"hello from the phone\n" * 5000
FILE_PORT = 1739


def packet(kind, body, **more):
    """One line of the protocol."""
    said = {"id": int(time.time() * 1000), "type": kind, "body": body, **more}
    return json.dumps(said).encode() + b"\n"


IDENTITY = packet(
    "kdeconnect.identity",
    {
        "deviceId": ID,
        "deviceName": "Test phone",
        "deviceType": "phone",
        "protocolVersion": 8,
        "incomingCapabilities": ["kdeconnect.lock", "kdeconnect.losos.status"],
        "outgoingCapabilities": [
            "kdeconnect.lock.request",
            "kdeconnect.losos.request",
            "kdeconnect.share.request",
        ],
    },
)


def openssl(*words, given=b""):
    """What openssl prints."""
    return subprocess.run(["openssl", *words], input=given, capture_output=True, check=True).stdout


def public_key(certificate):
    """The public key of a certificate, as the code is made of it."""
    pem = openssl("x509", "-pubkey", "-noout", given=ssl.DER_cert_to_PEM_cert(certificate).encode())
    return openssl("pkey", "-pubin", "-outform", "DER", given=pem)


def tls(server):
    """TLS 1.2, which is what Apple's side of KDE Connect speaks."""
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER if server else ssl.PROTOCOL_TLS_CLIENT)
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    context.maximum_version = ssl.TLSVersion.TLSv1_2
    context.load_cert_chain(CERTIFICATE, KEY)
    return context


def send_file(link):
    """Offers a file, and gives it to whoever fetches it."""
    with socket.create_server(("", FILE_PORT), family=socket.AF_INET6, dualstack_ipv6=True) as door:
        offer = {"payloadSize": len(FILE), "payloadTransferInfo": {"port": FILE_PORT}}
        link.sendall(packet("kdeconnect.share.request", {"filename": "hello.txt"}, **offer))
        caller, _ = door.accept()
        with tls(server=True).wrap_socket(caller, server_side=True) as fetch:
            fetch.sendall(FILE)


def obey(links):
    """Does what is written to /run/phone/do, over the newest connection."""
    while True:
        with open(DO) as orders:
            for order in orders:
                match order.strip():
                    case "lock":
                        ask = packet("kdeconnect.lock.request", {"setLocked": True})
                        links[-1].sendall(ask)
                    case "status":
                        ask = packet("kdeconnect.losos.request", {"request": "status"})
                        links[-1].sendall(ask)
                    case "send":
                        send_file(links[-1])


def listen(link):
    """Prints what the computer says, and accepts when it asks to pair."""
    with open(CERTIFICATE) as own:
        keys = [public_key(ssl.PEM_cert_to_DER_cert(own.read())), public_key(link.getpeercert(True))]
    for line in link.makefile("rb"):
        said = json.loads(line)
        print("got", json.dumps(said, sort_keys=True))
        if said["type"] == "kdeconnect.pair" and said["body"]["pair"]:
            both = max(keys) + min(keys) + str(said["body"]["timestamp"]).encode()
            print("code", hashlib.sha256(both).hexdigest()[:8].upper())
            # Time for a person to compare the two.
            time.sleep(5)
            link.sendall(packet("kdeconnect.pair", {"pair": True}))


def main():
    """Waits for the computer, one call after another."""
    if not os.path.exists(KEY):
        openssl(
            *"req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -noenc -days 3650".split(),
            *("-subj", f"/O=KDE/OU=KDE Connect/CN={ID}", "-keyout", KEY, "-out", CERTIFICATE),
        )
        os.mkfifo(DO)
    links = []
    threading.Thread(target=obey, args=(links,), daemon=True).start()
    # The computer may have found no address but an IPv6 one yet.
    both = {"family": socket.AF_INET6, "dualstack_ipv6": True}
    with socket.create_server(("", PORT), **both) as door:
        while True:
            caller, _ = door.accept()
            hello = caller.makefile("rb", buffering=0).readline()
            print("hello", hello.decode().strip())
            computer = json.loads(hello)["body"]["deviceId"]
            try:
                link = tls(server=False).wrap_socket(caller, server_hostname=computer)
                link.sendall(IDENTITY)
                links.append(link)
                listen(link)
            except OSError as error:
                print("lost", error)
            print("gone")


main()
