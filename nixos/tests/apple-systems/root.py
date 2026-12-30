"""root.py PROGRAM ROOT DEVICE: a system's root folder with program.c as its first program.

Apple's kernel starts a program through /usr/lib/dyld, so that is it as well.
"""

import struct
import sys
from pathlib import Path

PAGE = 0x4000
code = Path(sys.argv[1]).read_bytes()
code = code.ljust(-(-len(code) // PAGE) * PAGE, b"\0")
root = Path(sys.argv[2])
device = sys.argv[3]


def segment(name, address, size, offset, stored, access):
    return struct.pack(
        "<II16sQQQQIIII", 0x19, 72, name, address, size, offset, stored, access, access, 0, 0
    )


def mach_o(kind, base):
    """The code as a Mach-O file: 2 is a program, 7 the dynamic linker."""
    commands = [
        segment(b"__TEXT", base, PAGE + len(code), 0, PAGE, 5),
        segment(b"__CODE", base + PAGE, len(code), PAGE, len(code), 7),
        # Built for iOS 27.
        struct.pack("<IIIIII", 0x32, 24, 2, 0x1B0000, 0x1B0000, 0),
        # Starts at the code's first byte.
        struct.pack("<IIII33QQ", 5, 288, 6, 68, *[0] * 32, base + PAGE, 0),
    ]
    if kind == 2:
        commands.insert(0, segment(b"__PAGEZERO", 0, base, 0, 0, 0))
    body = b"".join(commands)
    flags = 0x200000 if kind == 2 else 0
    header = struct.pack(
        "<IiiIIIII", 0xFEEDFACF, 0x100000C, 0, kind, len(commands), len(body), flags, 0
    )
    return (header + body).ljust(PAGE, b"\0") + code


def write(path, data, mode=0o644):
    file = root / path
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(data)
    file.chmod(mode)


def node(properties, children=()):
    """A device tree's node, as Apple's firmware has them."""
    out = struct.pack("<II", len(properties), len(children))
    for name, value in properties:
        padded = value.ljust(-(-len(value) // 4) * 4, b"\0")
        out += name.encode().ljust(32, b"\0") + struct.pack("<I", len(value)) + padded
    return out + b"".join(children)


write("usr/lib/dyld", mach_o(7, 0), 0o755)
write("sbin/launchd", mach_o(2, 0x100000000), 0o755)

# A shared cache of no libraries: its header and one page.
cache = bytearray(PAGE)
cache[:16] = b"dyld_v1  arm64e\0"
struct.pack_into("<II", cache, 0x10, 0x200, 1)
struct.pack_into("<Q", cache, 0xE8, 0x4000000)
struct.pack_into("<QQQII", cache, 0x200, 0x180000000, PAGE, 0, 1, 1)
write("System/Library/Caches/com.apple.dyld/dyld_shared_cache_arm64e", bytes(cache))

# A device that has a display and nothing else.
display = node(
    [
        ("name", b"disp0\0"),
        ("device_type", b"display-subsystem\0"),
        ("compatible", b"disp0\0"),
        ("primary", bytes(4)),
        ("dot-pitch-float", struct.pack("<f", 460)),
    ]
)
bus = node([("name", b"arm-io\0"), ("device_type", b"arm-io\0")], [display])
tree = node([("name", b"device-tree\0"), ("model", device.encode() + b"\0")], [bus])
write("../firmware/DeviceTree.test.im4p", tree)
# A television as small as a window, so that it is soon drawn.
if device.startswith("AppleTV"):
    identity = f"machine={device}\npanel_width=1280\npanel_height=720\npanel_ppi=160\n"
    write("System/Library/Caches/idroid/identity", identity.encode())

# What an unpacked system has, and one that has started before.
write("private/var/.data-volume", b"")
write("../disks/disk0s1", b"")
for folder in ("dev", "private/tmp", "tmp", "var"):
    (root / folder).mkdir(parents=True, exist_ok=True)
