"""What the test has an app do, by its first argument, in an app's machine."""

import ctypes
import os
import socket
import sys

import gi

gi.require_version("GdkPixbuf", "2.0")
gi.require_version("Gst", "1.0")
from gi.repository import GdkPixbuf, Gio, GLib, Gst  # noqa: E402

PORTAL = "org.freedesktop.portal.Desktop"
OBJECT = "/org/freedesktop/portal/desktop"


def names():
    """The names on the session bus the app sees."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    reply = bus.call_sync(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "ListNames",
        None,
        None,
        Gio.DBusCallFlags.NONE,
        -1,
    )
    print("\n".join(n for n in reply.unpack()[0] if not n.startswith(":")))


def network():
    """Looks a name up and connects to it."""
    socket.create_connection(("dl.flathub.org", 443), timeout=10).close()
    print("connected")


def reach(port, *addresses):
    """Which of the addresses something listens at."""
    for address in addresses:
        try:
            socket.create_connection((address, int(port)), timeout=5).close()
            print(address)
        except OSError:
            pass


def picture(path):
    """Reads a picture and says its size."""
    read = GdkPixbuf.Pixbuf.new_from_file(path)
    print(read.get_width(), "by", read.get_height())


def opengl():
    """What draws OpenGL for a window."""
    gi.require_version("Gtk", "4.0")
    from gi.repository import Gdk, Gtk

    Gtk.init()
    context = Gdk.Display.get_default().create_gl_context()
    context.realize()
    context.make_current()
    gl = ctypes.CDLL("libGLESv2.so.2")
    gl.glGetString.restype = ctypes.c_char_p
    print(gl.glGetString(0x1F01).decode())  # GL_RENDERER


def play():
    """Two seconds of a tone."""
    Gst.init()
    line = "audiotestsrc num-buffers=90 ! audioconvert ! pulsesink"
    pipeline = Gst.parse_launch(line)
    pipeline.set_state(Gst.State.PLAYING)
    ended = Gst.MessageType.EOS | Gst.MessageType.ERROR
    message = pipeline.get_bus().timed_pop_filtered(30 * Gst.SECOND, ended)
    pipeline.set_state(Gst.State.NULL)
    if message is None or message.type != Gst.MessageType.EOS:
        sys.exit(f"no sound: {message and message.parse_error()}")
    print("played")


def secret():
    """The app's secret from the portal, as libsecret asks for it."""
    loop = GLib.MainLoop()
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    ours, theirs = os.pipe()
    files = Gio.UnixFDList.new()
    files.append(theirs)
    os.close(theirs)
    ended = []

    def response(_bus, _sender, _path, _interface, _signal, parameters):
        ended.append(parameters.unpack()[0])
        loop.quit()

    request = f"{PORTAL.removesuffix('.Desktop')}.Request"
    bus.signal_subscribe(PORTAL, request, "Response", None, None, 0, response)
    bus.call_with_unix_fd_list_sync(
        PORTAL,
        OBJECT,
        "org.freedesktop.portal.Secret",
        "RetrieveSecret",
        GLib.Variant("(ha{sv})", (0, {})),
        None,
        Gio.DBusCallFlags.NONE,
        -1,
        files,
        None,
    )
    del files
    GLib.timeout_add_seconds(60, lambda: sys.exit("no secret came"))
    loop.run()
    with open(ours, "rb") as pipe:
        print(ended[0], pipe.read().hex())


def choose(folder):
    """Asks for a file from `folder`, reads it and writes a line to it."""
    loop = GLib.MainLoop()
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    options = {"current_folder": GLib.Variant.new_bytestring(folder.encode())}
    status = []

    def response(_bus, _sender, _path, _interface, _signal, parameters):
        code, results = parameters.unpack()
        if code != 0:
            print(f"cancelled: {code}")
            status.append(1)
        else:
            path = Gio.File.new_for_uri(results["uris"][0]).get_path()
            print(f"path={path}")
            with open(path, encoding="utf-8") as file:
                print(f"read={file.read().strip()}")
            with open(path, "a", encoding="utf-8") as file:
                file.write("from the app\n")
        loop.quit()

    bus.signal_subscribe(
        PORTAL,
        "org.freedesktop.portal.Request",
        "Response",
        None,
        None,
        Gio.DBusSignalFlags.NONE,
        response,
    )
    bus.call_sync(
        PORTAL,
        OBJECT,
        "org.freedesktop.portal.FileChooser",
        "OpenFile",
        GLib.Variant("(ssa{sv})", ("", "Pick a file for the test", options)),
        None,
        Gio.DBusCallFlags.NONE,
        -1,
    )
    GLib.timeout_add_seconds(60, lambda: sys.exit("nothing was picked"))
    loop.run()
    sys.exit(status[0] if status else 0)


def portal():
    """The machine's Flatpak portal, as zypak asks for it on the session bus."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    reply = bus.call_sync(
        "org.freedesktop.portal.Flatpak",
        "/org/freedesktop/portal/Flatpak",
        "org.freedesktop.DBus.Properties",
        "Get",
        GLib.Variant("(ss)", ("org.freedesktop.portal.Flatpak", "version")),
        GLib.VariantType("(v)"),
        Gio.DBusCallFlags.NONE,
        -1,
    )
    print(reply.unpack()[0])


{
    "names": names,
    "network": network,
    "opengl": opengl,
    "picture": picture,
    "reach": reach,
    "secret": secret,
    "play": play,
    "choose": choose,
    "portal": portal,
}[sys.argv[1]](*sys.argv[2:])
