"""A stand-in for the portal backend whose dialog asks the person
(flatpak-folders.nix). Each question becomes a line of the file `asked`, and
its answer is the number in the file `answer`: 0 allows, 1 refuses, 2 is the
dialog closed. Without that file the dialog stays up."""

import pathlib
import sys

from gi.repository import Gio, GLib

folder = pathlib.Path(sys.argv[1])
interfaces = Gio.DBusNodeInfo.new_for_xml("""<node>
  <interface name="org.freedesktop.impl.portal.Access">
    <method name="AccessDialog">
      <arg type="o" direction="in"/><arg type="s" direction="in"/>
      <arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="a{sv}" direction="in"/>
      <arg type="u" direction="out"/><arg type="a{sv}" direction="out"/>
    </method>
  </interface>
  <interface name="org.freedesktop.impl.portal.Request"><method name="Close"/></interface>
</node>""").interfaces


def log(line):
    with (folder / "asked").open("a") as asked:
        print(line, file=asked, flush=True)


def ask(bus, _sender, _path, _interface, _method, arguments, call):
    handle, app, _window, title, subtitle, body, _options = arguments.unpack()
    log(f"{app}|{title}|{subtitle}|{body}")
    done = []

    def answer(response):
        if not done:
            done.append(response)
            call.return_value(GLib.Variant("(ua{sv})", (response, {})))
            bus.unregister_object(request)

    def close(_bus, _sender, _path, _interface, _method, _arguments, closing):
        closing.return_value(None)
        log(f"{app}|closed")
        answer(2)

    def look():
        if (folder / "answer").exists():
            answer(int((folder / "answer").read_text()))
        return not done

    request = bus.register_object(handle, interfaces[1], close, None, None)
    GLib.timeout_add(100, look)


bus = Gio.bus_get_sync(Gio.BusType.SESSION)
bus.register_object("/org/freedesktop/portal/desktop", interfaces[0], ask, None, None)
Gio.bus_own_name_on_connection(
    bus, "org.freedesktop.impl.portal.desktop.losos", Gio.BusNameOwnerFlags.NONE, None, None
)
GLib.MainLoop().run()
