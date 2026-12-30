"""Stand-ins for the parts of a desktop that packages.nix needs: the person's
notifications, each a line of the file that is the first argument, and iDroid's
helper in iOS, at the socket that is the second one. The helper keeps the app
it is told to install, in the folder of the notifications."""

import http.server
import json
import pathlib
import shutil
import socketserver
import sys
import threading

from gi.repository import Gio, GLib

said, socket = (pathlib.Path(argument) for argument in sys.argv[1:])
interface = Gio.DBusNodeInfo.new_for_xml("""<node>
  <interface name="org.freedesktop.Notifications">
    <method name="Notify">
      <arg type="s" direction="in"/><arg type="u" direction="in"/>
      <arg type="s" direction="in"/><arg type="s" direction="in"/>
      <arg type="s" direction="in"/><arg type="as" direction="in"/>
      <arg type="a{sv}" direction="in"/><arg type="i" direction="in"/>
      <arg type="u" direction="out"/>
    </method>
  </interface>
</node>""").interfaces[0]


def notify(_bus, _sender, _path, _interface, _method, arguments, call):
    title, text, _, _, timeout = arguments.unpack()[3:]
    with said.open("a") as file:
        print(f"{title}|{text}|{timeout}", file=file)
    call.return_value(GLib.Variant("(u)", (1,)))


class Helper(http.server.BaseHTTPRequestHandler):
    def address_string(self):
        return "ios"

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if asked["method"] == "apps.install":
            app = socket.parent / "root" / asked["params"]["path"].lstrip("/")
            shutil.move(app, said.parent / "ios.ipa")
        answer = b'{"result":{}}'
        self.send_response(200)
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)


def helper():
    socket.parent.mkdir(parents=True, exist_ok=True)
    socket.unlink(missing_ok=True)
    socketserver.UnixStreamServer(str(socket), Helper).serve_forever()


threading.Thread(target=helper, daemon=True).start()
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
bus.register_object("/org/freedesktop/Notifications", interface, notify, None, None)
Gio.bus_own_name_on_connection(
    bus, "org.freedesktop.Notifications", Gio.BusNameOwnerFlags.NONE, None, None
)
GLib.MainLoop().run()
