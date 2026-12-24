import os
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DBusGMainLoop(set_as_default=True)
home = os.environ["HOME"]
bus = dbus.SessionBus()
name = dbus.service.BusName("org.freedesktop.impl.portal.desktop.gtk", bus)


def seen(title):
    with open(os.path.join(home, ".portal-test-titles"), "a") as f:
        f.write(title + "\n")


class Chooser(dbus.service.Object):
    @dbus.service.method("org.freedesktop.impl.portal.FileChooser", in_signature="osssa{sv}", out_signature="ua{sv}")
    def OpenFile(self, handle, app_id, parent, title, options):
        # The person's drives, which the dialog shows; not readable, no answer.
        os.listdir("/run/media/" + os.path.basename(home))
        seen(title)
        picked = "/Documents/project" if options.get("directory", False) else "/Documents/report.txt"
        return (0, {"uris": dbus.Array(["file://" + home + picked], signature="s")})

    @dbus.service.method("org.freedesktop.impl.portal.FileChooser", in_signature="osssa{sv}", out_signature="ua{sv}")
    def SaveFile(self, handle, app_id, parent, title, options):
        seen(title)
        return (0, {"uris": dbus.Array(["file://" + home + "/Documents/saved.txt"], signature="s")})


Chooser(bus, "/org/freedesktop/portal/desktop")
GLib.MainLoop().run()
