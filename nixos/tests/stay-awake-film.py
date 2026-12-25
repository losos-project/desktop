# A film for stay-awake.nix. It stands in for the portal's frontend, the only
# one derisk's backend answers, and asks as the frontend does for an app that
# wants no idle screen and no sleep. Stopped, it closes nothing: the backend
# notices that the frontend is gone.
import dbus
import signal

IDLE_AND_SUSPEND = 8 | 4

bus = dbus.SessionBus()
bus.request_name("org.freedesktop.portal.Desktop")
backend = bus.get_object("org.freedesktop.impl.portal.desktop.derisk", "/org/freedesktop/portal/desktop")
backend.Inhibit(
    dbus.ObjectPath("/org/test/film"),
    "org.example.Film",
    "",
    dbus.UInt32(IDLE_AND_SUSPEND),
    {"reason": "a film"},
    dbus_interface="org.freedesktop.impl.portal.Inhibit",
    timeout=600,
)
signal.pause()
