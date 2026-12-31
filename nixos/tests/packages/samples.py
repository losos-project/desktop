"""Packages of every kind for packages.nix, each with no more in it than what
says its kind. Written into the folder that is the argument."""

import pathlib
import struct
import subprocess
import sys
import tarfile
import zipfile

folder = pathlib.Path(sys.argv[1])
folder.mkdir(parents=True, exist_ok=True)


def windows(name, processor=0x8664, flags=0x22, subsystem=2):
    head = bytearray(0x80 + 0xF0 + 24)
    head[:2] = b"MZ"
    head[0x18] = 0x40
    head[0x3C] = 0x80
    head[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", head, 0x84, processor, 0, 0, 0, 0, 0xF0, flags)
    struct.pack_into("<H", head, 0x98, 0x20B)
    struct.pack_into("<H", head, 0x80 + 92, subsystem)
    (folder / name).write_bytes(head)


def archive(name, *files, content=b"x"):
    with zipfile.ZipFile(folder / name, "w", zipfile.ZIP_DEFLATED) as package:
        for file in files:
            package.writestr(file, content)


def installer(name):
    head = bytearray(2048)
    head[:8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"
    struct.pack_into("<HHHH", head, 24, 0x3E, 3, 0xFFFE, 9)
    head[48] = 1
    head[1024:1034] = "Root ".encode("utf-16-le")
    head[1024 + 80 : 1024 + 96] = bytes.fromhex("84100c0000000000c000000000000046")
    (folder / name).write_bytes(head)


windows("setup.exe")
windows("part.dll", flags=0x2022)
windows("arm.exe", processor=0xAA64)
installer("office.msi")
archive("store.msix", "AppxManifest.xml", "app.exe")
archive("notes.apk", "AndroidManifest.xml", "classes.dex", "resources.arsc")
archive("parts.xapk", "base.apk", "config.en.apk")
archive("chess.ipa", "Payload/", "Payload/Chess.app/Info.plist")
archive("show.ipa", "Payload/Show.app/Info.plist", content=b"<string>AppleTVOS</string>")
archive("tidy.zip", "Tidy.app/Contents/Info.plist")
archive("letters.zip", "letter.txt")
(folder / "tidy.dmg").write_bytes(b"x" * 1536 + b"koly" + bytes(508))
(folder / "tidy.pkg").write_bytes(b"xar!" + struct.pack(">HHQQI", 28, 1, 0, 0, 1))
(folder / "tool.deb").write_bytes(b"!<arch>\ndebian-binary   0           0     0     100644  4         `\n2.0\n")
(folder / "tool.rpm").write_bytes(b"\xed\xab\xee\xdb\x03" + bytes(91))
(folder / "tool.AppImage").write_bytes(b"\x7fELF\x02\x01\x01\0AI\x02" + bytes(53))
(folder / "tool.snap").write_bytes(b"hsqs" + bytes(92))
with tarfile.open(folder / "tool.tar.xz", "w:xz") as packed:
    packed.add(folder / "tool.deb", "tool-1.0/tool.deb")
with zipfile.ZipFile(folder / "image.zip", "w") as packed:
    packed.write(folder / "tidy.dmg", "Tidy.dmg")
# A disc as Office's, one that starts a PC, and one with pictures.
for name, files in {
    "office.iso": ["setup.exe", "autorun.inf", "office/data.cab"],
    "system.iso": ["setup.exe", "efi/boot/bootx64.efi"],
    "trip.iso": ["trip.jpg"],
}.items():
    disc = folder.parent / "disc" / name
    for file in files:
        (disc / file).parent.mkdir(parents=True, exist_ok=True)
        (disc / file).write_bytes((folder / "setup.exe").read_bytes())
    make = ["genisoimage", "-quiet", "-J", "-R", "-o", folder / name, disc]
    subprocess.run(make, check=True)
(folder / "holiday.jpg").write_bytes((folder / "setup.exe").read_bytes())
