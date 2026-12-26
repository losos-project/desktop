# An app that wants a picture of an area, for portal-picker.nix. It stands in
# for the portal's frontend, the only one derisk's backend answers, and
# writes down the answer: its number and where the picture is.
import dbus
import os
import pathlib

AREA = 4

bus = dbus.SessionBus()
bus.request_name("org.freedesktop.portal.Desktop")
backend = bus.get_object("org.freedesktop.impl.portal.desktop.derisk", "/org/freedesktop/portal/desktop")
response, results = backend.Screenshot(
    dbus.ObjectPath("/org/freedesktop/portal/desktop/request/1_1/paint"),
    "org.example.Paint",
    "",
    {"interactive": True, "target": dbus.UInt32(AREA)},
    dbus_interface="org.freedesktop.impl.portal.Screenshot",
    timeout=1200,
)
home = pathlib.Path.home()
(home / "answer.part").write_text(f"{response} {results.get('uri', '')}\n")
os.rename(home / "answer.part", home / "answer")
