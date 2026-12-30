import os
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DBusGMainLoop(set_as_default=True)
home = os.environ["HOME"]
bus = dbus.SessionBus()
# GTK's last, as it is the one the unit waits for.
names = [dbus.service.BusName("org.freedesktop.impl.portal.desktop." + backend, bus) for backend in ("derisk", "gtk")]


def seen(title):
    with open(os.path.join(home, ".portal-test-titles"), "a") as f:
        f.write(title + "\n")


class Request(dbus.service.Object):
    """An open dialog, which only the app can end."""

    def __init__(self, handle, title, answer):
        super().__init__(bus, handle)
        self.title, self.answer = title, answer

    @dbus.service.method("org.freedesktop.impl.portal.Request")
    def Close(self):
        seen(self.title + " closed")
        self.answer(2, {})
        self.remove_from_connection()


class Backends(dbus.service.Object):
    @dbus.service.method("org.freedesktop.impl.portal.FileChooser", in_signature="osssa{sv}", out_signature="ua{sv}", async_callbacks=("answer", "fail"))
    def OpenFile(self, handle, app_id, parent, title, options, answer, fail):
        if title == "Cancelled":
            # As late as GTK's, which exports its object once the dialog shows.
            GLib.timeout_add(2000, lambda: Request(handle, title, answer) and False)
            return
        # The person's drives, which the dialog shows; not readable, no answer.
        os.listdir("/run/media/" + os.path.basename(home))
        seen(title)
        picked = "/Documents/project" if options.get("directory", False) else "/Documents/report.txt"
        answer(0, {"uris": dbus.Array(["file://" + home + picked], signature="s")})

    @dbus.service.method("org.freedesktop.impl.portal.FileChooser", in_signature="osssa{sv}", out_signature="ua{sv}")
    def SaveFile(self, handle, app_id, parent, title, options):
        seen(title)
        return (0, {"uris": dbus.Array(["file://" + home + "/Documents/saved.txt"], signature="s")})

    @dbus.service.method("org.freedesktop.impl.portal.Access", in_signature="osssssa{sv}", out_signature="ua{sv}")
    def AccessDialog(self, handle, app_id, parent, title, subtitle, body, options):
        seen(f"{app_id}: {title} {options.get('grant_label')}")
        return (0, {})

    @dbus.service.method("org.freedesktop.impl.portal.Screenshot", in_signature="ossa{sv}", out_signature="ua{sv}", sender_keyword="sender")
    def Screenshot(self, handle, app_id, parent, options, sender):
        # derisk's backend refuses everyone but the frontend.
        if sender != bus.get_name_owner("org.freedesktop.portal.Desktop"):
            raise dbus.exceptions.DBusException("not the frontend", name="org.freedesktop.portal.Error.NotAllowed")
        seen(f"{app_id} interactive {bool(options.get('interactive', False))}")
        return (1, {})


Backends(bus, "/org/freedesktop/portal/desktop")
GLib.MainLoop().run()
