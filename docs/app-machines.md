# App machines

An app from Flathub is someone else's code. On a PC with KVM it can run in a
machine of its own: a [libkrun](https://github.com/containers/libkrun)
machine that starts when the app is opened and ends when the app does. It
has no disk image, no firmware and no login, and libvirt has no part in it.

`losos-app-machine` (`src/losos-app-machine`) makes these machines. The
image does not use it yet. Flatpak apps still run in
[the Flatpak machine](hypervisor.md#the-flatpak-machine) until everything
that one does works here too.

## How an app opens

Flatpak and its apps are installed on the host, but no app's code runs
there. The package brings its own `flatpak`. Flatpak writes that command
into every launcher it makes, so the app grid, the terminal, D-Bus and other
programs all open an app the same way:

1. `flatpak run <app>` asks Flatpak what the app may do, with your changes
   to its permissions applied.
2. It starts the app's part of the session bus and its way to the screen.
3. It has rootless Podman run a container whose runtime is crun's `krun`.
   crun starts the container's first program as the first program of a
   libkrun machine, with a kernel of its own.
4. In the machine, `flatpak run` opens the app, under Flatpak's own sandbox.

Every other `flatpak` command, such as `install` or `list`, is Flatpak's own.

## What the app reaches

The machine shares folders with the host and has a few of the host's sockets.
Each socket is a vsock port, which libkrun connects to one Unix socket.

| | How |
| --- | --- |
| Programs and installed apps | the Nix store and Flatpak's folders, read-only |
| Its own data | `~/.var/app/<app>`, and nothing else of your home |
| Files you open with it or pick in a dialog | the document portal's folder for the app |
| Windows and the clipboard | waypipe, on port 7350. The compositor knows the windows as a sandboxed app's. An app that only knows X11 gets xwayland-satellite, in its own machine |
| Portals, notifications and its own D-Bus names | `xdg-dbus-proxy` on the host, on port 7351 |
| Sound | the person's sound server, on port 7352, if the app has the permission |
| The network | a network card through passt, if the app has the permission |

The host decides all of this from the app's permissions, before the machine
starts. Flatpak in the machine applies them again, but the host does not
count on it.

The portals see the app as the Flatpak app it is, because the proxy has the
same `/.flatpak-info` Flatpak gives its own. So a file dialog, the theme or a
notification works as it does for an app on the host.

## What differs from Flatpak on the host

- **Your home.** An app that Flatpak lets into your home folder finds an
  empty one there, kept in `~/.local/share/losos-app-machine/<app>`. Your own
  files reach it through a file dialog or by opening them with it.
- **The session bus.** Of the services an app's permissions name, it gets
  notifications, the tray, and keeping the screen on. The others stay out of
  reach, because some of them start programs on the host for whoever asks.
- **Open files over the bus.** Two programs on one computer can hand each
  other an open file over D-Bus, and nothing carries one out of a machine.
  The app is told so when it connects. Portals that need it, such as screen
  sharing, the camera and the secret portal, do not work.
- **The graphics card.** The machine has none, and apps draw on the
  processor.

An app's machine may use up to half the memory, 8 GiB at most, and up to 8
processors. The memory is a limit. The host gives a page only when the
machine first touches it.

## KVM

libkrun has no emulation. Without `/dev/kvm`, because the processor has no
virtualisation or the firmware has it off, an app does not open.

## Testing

`tools/app-machine-test/run` installs GNOME Calculator from Flathub and
opens it from its launcher. It tries the window, over Wayland and over X11,
the clipboard, a file dialog, sound and the network, and checks what the app
may not reach.
`.github/workflows/app-machines.yml` runs it on a runner with KVM.
