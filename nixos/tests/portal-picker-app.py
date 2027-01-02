# An app that wants a picture of an area, a place to save a file, or the
# camera, for portal-picker.nix. It stands in for the portal's frontend, the
# only one derisk's backend answers, and writes down the answer: its number
# and the address of the picture or the file.
import dbus
import os
import pathlib
import sys

AREA = 4

what = sys.argv[1]
home = pathlib.Path.home()
bus = dbus.SessionBus()
bus.request_name("org.freedesktop.portal.Desktop")
backend = bus.get_object("org.freedesktop.impl.portal.desktop.derisk", "/org/freedesktop/portal/desktop", introspect=False)
portal = "org.freedesktop.impl.portal."
asked = (dbus.ObjectPath("/org/freedesktop/portal/desktop/request/1_1/" + what), "org.example.Paint", "")
if what == "picture":
    options = dbus.Dictionary({"interactive": True, "target": dbus.UInt32(AREA)}, signature="sv")
    response, results = backend.Screenshot(*asked, options, dbus_interface=portal + "Screenshot", timeout=1200)
    address = results.get("uri", "")
elif what == "camera":
    options = dbus.Dictionary({"grant_label": "Allow", "deny_label": "Deny"}, signature="sv")
    response, results = backend.AccessDialog(*asked, "Use the camera?", "", "", options, dbus_interface=portal + "Access", timeout=1200)
    address = ""
else:
    options = dbus.Dictionary({"current_name": "drawing.png", "current_folder": dbus.ByteArray(bytes(home) + b"\0")}, signature="sv")
    response, results = backend.SaveFile(*asked, "Save the drawing", options, dbus_interface=portal + "FileChooser", timeout=1200)
    address = next(iter(results.get("uris", [])), "")
(home / "answer.part").write_text(f"{response} {address}\n")
os.rename(home / "answer.part", home / f"{what}.answer")
