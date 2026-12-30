"""From the request to open an app to its window on the screen, then from a
key to what it writes there. Looks at the X screen derisk draws to."""
import ctypes, json, os, random, socket, subprocess, sys, time

W, H, TOP = 1280, 800, 60
x = ctypes.CDLL("libX11.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
x.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x.XDefaultRootWindow.restype = ctypes.c_ulong
x.XGetImage.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_int] * 2 + [ctypes.c_uint] * 2 + [ctypes.c_ulong, ctypes.c_int]
x.XGetImage.restype = ctypes.c_void_p
x.XDestroyImage = x.XDestroyImage
x.XDestroyImage.argtypes = [ctypes.c_void_p]


class XImage(ctypes.Structure):
    _fields_ = [("width", ctypes.c_int), ("height", ctypes.c_int), ("xoffset", ctypes.c_int), ("format", ctypes.c_int),
                ("data", ctypes.c_void_p), ("byte_order", ctypes.c_int), ("bitmap_unit", ctypes.c_int),
                ("bitmap_bit_order", ctypes.c_int), ("bitmap_pad", ctypes.c_int), ("depth", ctypes.c_int),
                ("bytes_per_line", ctypes.c_int)]


d = x.XOpenDisplay(b":77")
root = x.XDefaultRootWindow(d)


def rows(ys):
    out = []
    for y in ys:
        img = x.XGetImage(d, root, 0, y, W, 1, 0xFFFFFFFF, 2)
        i = ctypes.cast(img, ctypes.POINTER(XImage)).contents
        out.append(ctypes.string_at(i.data, i.bytes_per_line))
        x.XDestroyImage(img)
    return out


LINES = list(range(TOP, H - 80, 24))


def changed(a, b):
    """The part of the looked at pixels that differ."""
    n = sum(p != q for r, s in zip(a, b) for p, q in zip(memoryview(r).cast("I"), memoryview(s).cast("I")))
    return n / (len(a) * W)


def ask(action):
    s = socket.socket(socket.AF_UNIX)
    s.connect(os.environ["XDG_RUNTIME_DIR"] + "/derisk/agent.sock")
    s.sendall((json.dumps({"method": "dispatch", "actions": [action]}) + "\n").encode())
    s.settimeout(3)
    try:
        return s.recv(4000).decode()
    except OSError:
        return "?"


def shot(name):
    subprocess.run(["import", "-display", ":77", "-window", "root", f"{sys.argv[1]}/{name}.png"])


def wait(before, least, limit):
    """Until `least` of the screen changed, and then until it stays."""
    t = time.perf_counter()
    while True:
        now = rows(LINES)
        if now != before and changed(before, now) >= least:
            return (time.perf_counter() - t) * 1000
        if time.perf_counter() - t > limit:
            return None


for app in sys.argv[2:]:
    before = rows(LINES)
    t = time.perf_counter()
    rows(LINES)
    look = (time.perf_counter() - t) * 1000
    s = socket.socket(socket.AF_UNIX)
    s.connect(os.environ["XDG_RUNTIME_DIR"] + "/derisk/agent.sock")
    s.sendall((json.dumps({"method": "dispatch", "actions": [{"action": "launch", "app": app + ".desktop"}]}) + "\n").encode())
    first = wait(before, 0.008, 60)
    print(f"CLICK {app}: on screen after {first and round(first, 1)} ms (a look takes {look:.1f} ms)", flush=True)
    now = rows(LINES)
    t = time.perf_counter()
    subprocess.run(["xdotool", "key", str(random.randrange(1, 9))], env={**os.environ, "DISPLAY": ":77"})
    sent = (time.perf_counter() - t) * 1000
    key = wait(now, 0.00001, 10)
    print(f"CLICK {app}: the screen changes {key and round(sent + key, 1)} ms after a key", flush=True)
    time.sleep(2)
    shot(app)
    subprocess.run(['cat', '/proc/loadavg'])
