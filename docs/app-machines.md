# Containers for downloaded files

An installed Flatpak app opens [without a container](flatpak-apps.md), under
Flatpak's own sandbox. A file you downloaded opens with its app in a container
made for it, which is thrown away once you close the app. It is a
[libkrun](https://github.com/containers/libkrun) machine: a container with a
kernel of its own. It has no disk image, no firmware and no login, and does
not appear among your [machines](hypervisor.md).

| What you open | Where it opens |
| --- | --- |
| an installed app, or a file of yours with it | under Flatpak's sandbox, with the app's data |
| a downloaded file | in a container. The app has that file and nothing else: not its own data, nor files you gave it before. You can save changes to the file. Whatever else the app leaves is thrown away |
| an app that you installed from a file | in a container each time. It keeps its data |

A file that breaks out of the app and of Flatpak's sandbox then finds a kernel
that is not your computer's, and an app without your things in it. This takes
time at each start and memory, and
[some features](#what-differs-from-flatpak-on-the-host).

## What counts as downloaded

- **A file in your Downloads folder**, or in a folder in there. It is the
  folder that `~/.config/user-dirs.dirs` names.
- **A file in another app's data**, such as what a mail app opens from a mail.
- **A file with a note of the address it came from**
  (`user.xdg.origin.url`), wherever it is. Some programs that download files
  write one. Danube does not.
- **An app from a `.flatpak` file**, or from a `.flatpakref` of a store that
  this computer does not have. Flatpak makes a remote for such an app alone,
  marked with `xa.noenumerate`.

To have a file open like your others, copy it out of Downloads: a copy that
derisk's Files makes has no such note. A folder never counts, so a project in
Downloads that you open whole with an editor opens without a container.

derisk's own apps, such as its Files, Image Viewer and Editor, don't open
files in a container. Neither does an app that is open already when you pick a
file in its own dialog. A [package](packages.md) for another system goes to
that system.

`losos-app-machine` (`src/losos-app-machine`) makes these machines, and
`nixos/modules/flatpak-apps.nix` puts it in the image.

## How an app opens

Flatpak and its apps are installed on the host, but no code of an app in a
container runs there. The image's `flatpak` command is `losos-app-machine`'s.
Flatpak writes that command into every launcher it makes, so the app grid, the
terminal, D-Bus and other programs all open an app the same way:

1. `flatpak run <app>` asks Flatpak what the app may do, with your changes
   to its permissions applied.
2. It starts the app's part of the session bus and its way to the screen.
3. It has rootless Podman run a container whose runtime is crun's `krun`.
   crun starts the container's first program as the first program of a
   libkrun machine, with a kernel of its own.
4. In the machine, `flatpak run` opens the app, under
   [Flatpak's own sandbox](flatpak-sandbox.md).

Every other `flatpak` command, such as `install` or `list`, is Flatpak's own.

In a terminal, `flatpak run` is the app's: it gets a terminal of the same
size, or pipes when its input and output are pipes, and its exit status comes
back. Ctrl-C reaches it, and the machine ends when `flatpak` does, whatever
ends that: a signal, or logging out.

## What the app reaches

The machine shares folders with the host and has a few of the host's sockets.
Each socket is a vsock port, which libkrun connects to one Unix socket.

| | How |
| --- | --- |
| Programs and installed apps | the Nix store and Flatpak's folders, read-only |
| Its own data | an empty folder. An app that came as a file has `~/.var/app/<app>`, and nothing else of your home |
| Files you open with it or pick in a dialog | the document portal's folder for the app. Beside a downloaded file, the files the app was given before are covered |
| Windows and the clipboard | waypipe, on port 7350. The compositor knows the windows as a sandboxed app's. An app that only knows X11 gets xwayland-satellite, in its own machine |
| Portals and notifications | `xdg-dbus-proxy` on the host, on port 7351 |
| Its own D-Bus names | with a downloaded file they stay in the machine (`src/losos-app-machine/src/taken.rs`). On the host's bus the app would find the one that is open already, which has your things, and hand it the file |
| Its secret, to lock the passwords it stores | none with a downloaded file. For an app that came as a file, the host asks the secret portal for the app, and hands it over on port 7353 |
| Sound | a sound server for apps' machines, on port 7352, if the app has the permission |
| The network | a network card through passt, if the app has the permission |
| The graphics card | the commands to draw with it, unless you took it away. See [below](#the-graphics-card) |

The host decides all of this from the app's permissions, before the machine
starts. Flatpak in the machine applies them again, but the host does not
count on it.

The portals see the app as the Flatpak app it is, because the proxy has the
same `/.flatpak-info` Flatpak gives its own. So a file dialog, the theme or a
notification works as it does for an app on the host.

## If an app breaks out

An app that finds a hole in libkrun is then the program that ran its
machine, on the host. So that program has little: it runs as you in a
container of its own, whose files are the folders above and nothing else. It
has no capabilities, cannot gain any, and may not make the system calls that
start containers, mount folders or look into other programs
(`nixos/pkgs/app-machine-system-calls.nix`, on top of what Podman refuses).
passt, which carries the app's network, is under the same rules.

libkrun shares its whole container with the machine, and a container has
`/proc`, where a program's memory is a file. A machine whose kernel an app
has taken over could write itself into libkrun there, without any hole in it.
So that memory is hidden in the container, and so are the computer's devices
in `/sys` (`src/losos-app-machine/src/walls.rs`).

An app with the network cannot reach what listens on the host for the host's
own programs. pasta has an address for that, which is off here. DNS is
10.0.2.3 in the machine, forwarded to resolved on this PC.

## Sound

The permission is to play and to use the microphone. The person's own sound
server gives whoever connects much more: it loads modules, which make files
and open network ports as the person, writes a stream to any file the
stream's properties name, and tells of every other program's streams and
records them. Their own programs need it so, a USB sound card's machine
among them, so Flatpak apps have a second one, with a machine or without.

`losos-app-machine-sound.service` is another `pipewire-pulse`, listening at
`losos-app-machine/sound` in the person's runtime folder and playing to the
same speakers. What it is not:

- It loads no modules, and takes the properties that are for its own program
  out of what an app sends (`nixos/modules/flatpak-sound.conf`).
- An app finds the speakers and microphones, and only its own streams. It
  can neither change the speakers' volume nor see which programs run.
  WirePlumber decides this (`nixos/modules/flatpak-sound-access.lua`).
- What the speakers play is every app's sound, so recording it is refused.
- It sees nothing of the person's files, and of their servers only PipeWire.

All apps share this server, so an app that breaks it silences the others
until it has started again. If it is not there, an app has no sound. It never
gets the person's own.

## The graphics card

Every app has the graphics card, whether it asks for it or not. To take it
away, turn **GPU acceleration** off on the app's page in **Settings >
Privacy**, or run `flatpak override --user --nodevice=dri <app>`. It holds
from the app's next start.

The card itself stays with the host. The machine has a virtual one, and Mesa
in the machine sends what an app draws to it as Vulkan commands (Venus).
`virgl_render_server`, a program in the machine's container, runs them with
the host's own driver. OpenGL works too: Mesa's zink turns it into Vulkan in
the machine. Finished windows come back as pixels, through waypipe like any
other window's.

The launcher picks the card the screen is on, or else the first it can use
(`src/losos-app-machine/src/card.rs`). It knows AMD's, Intel's, nouveau's and
[NVIDIA's own](drivers.md#one-nvidia-card-for-the-desktop-and-the-machines)
drivers. On a card without 3D, or when the only card belongs to the
[gaming machine](gaming-machine.md), the app's machine has none and the app
draws on the processor. `VK_DRIVER_FILES` in the launcher's environment names
another Vulkan driver.

A card is one more way out of a machine. What an app sends reaches Mesa's
driver in the container and the kernel's driver on the host, and both have had
bugs that commands could use. An app that Flatpak runs without a machine
reaches the same two. So this is what the card adds, and no more:

- The container has the card's render node, which can draw but can neither
  see nor change what is on the screen, and of `/sys` only what a driver reads
  to know the card. NVIDIA's own driver draws through two more devices,
  `/dev/nvidiactl` and the card's `/dev/nvidia0`, which are there for it alone.
  CUDA's and the one that sets the screen stay out. Podman puts the computer's control groups in there too,
  and they are hidden. The other rules for [an app that breaks
  out](#if-an-app-breaks-out) stay as they are.
- `virglrenderer` is built and started for Vulkan alone. Its OpenGL, its
  video and its access to a card's own commands are left out. So are copies
  between images and memory of the host's, whose size it does not check
  (CVE-2026-130505).
- libkrun can also connect a machine with a card to the desktop's Wayland and
  PipeWire sockets. That is taken out.

## What differs from Flatpak on the host

- **Your home.** An app that Flatpak lets into your home folder finds an
  empty one there. With a downloaded file it is thrown away. That of an app
  that came as a file is kept in `~/.local/share/losos-app-machine/<app>`.
  Your own files reach it through a file dialog or by opening them with it.
- **Files the app had before.** Beside a downloaded file, a dialog cannot
  give the app a file that it was given another time.
- **Media keys.** They do not reach a player that has a downloaded file.
- **The session bus.** Of the services an app's permissions name, it gets
  notifications, the tray, and keeping the screen on. The others stay out of
  reach, because some of them start programs on the host for whoever asks.
- **Open files over the bus.** Two programs on one computer can hand each
  other an open file over D-Bus, and nothing carries one out of a machine.
  A call that has one gets an error, so portals that need it, such as screen
  sharing and the camera, do not work. The secret portal does, as below.
- **Sandboxes within the app.** Chromium's tabs and what reads pictures for
  GNOME's apps run in sandboxes of their own, which Flatpak's portal starts.
  The host's would start them on the host, so apps cannot reach it, and each
  machine has one of its own. Calls to `org.freedesktop.portal.Flatpak` on
  the session bus, including those from zypak, go to that portal, with the
  open files they pass. The portal looks at who connected to know the app, so
  `losos-app-machine caller` connects from within the app's sandbox. Other
  session-bus traffic still goes to the host's proxy.
- **The graphics card.** An app draws on it, but its windows cross to the
  desktop as pixels, which costs a copy. Video is decoded on the processor.

## An app's secret

Apps that store passwords, through libsecret, oo7 or Chromium, encrypt them
with a secret of the app's own. They call `RetrieveSecret` on the secret
portal with one end of a pipe, and the portal has GNOME's keyring write the
secret into it. Those apps ask as soon as they see the portal, whether or not
the bus passes open files. On a bus that refuses them, GLib closes the
connection, which ends most apps, and Chromium aborts.

So the machine's end of the bus says that it passes open files, and keeps
every message that has one:

1. The app calls `RetrieveSecret`. The guest keeps the message and the pipe,
   and connects to port 7353. It sends nothing there.
2. The launcher on the host asks the portal with a file of its own. It goes
   through the app's `xdg-dbus-proxy`, so the portal takes it for that app and
   answers with that app's secret. It sends the machine the portal's name on
   the bus, and once the keyring is unlocked, the result and the secret.
3. The guest answers the call, writes the secret into the app's pipe and
   sends the `Response` signal, as the portal would have.
4. A message with a file that is not this call gets the error
   `org.freedesktop.DBus.Error.NotSupported`.

The host reads nothing from the machine for this, and the machine can ask for
nothing but its app's secret, which the app may have anyway. A secret that did
not arrive whole is a failure and never a shorter secret. An app that cancels
its request does not close the keyring's dialog. The
secret is the one the app would get if it ran on the host.

The other portals that take a file could follow the same way, one at a time:
the guest keeps the message, and the host does the one thing it asks for.
`OpenURI.OpenFile` and `FileTransfer` would send a path in the app's own
folders, which the host opens without following links. `Print` would send the
file's bytes. Those do have the host read what a machine says, so each needs
more care than the secret.

An app's machine may use up to half the memory, 4 GiB at most, and up to 8
processors. The memory is a limit. The host gives a part of it only when the
machine first touches it, and gets back what the machine frees. It gives 2 MiB
at a time where it can: at 4 KiB at a time a calculator's window takes 1.9 s
to open, not 1.2 s. A higher limit costs memory in every machine, whose kernel
keeps a list of all it could have: a calculator that waits takes 356 MiB with
4 GiB and 431 MiB with 8 GiB.

## KVM

libkrun has no emulation. Without `/dev/kvm`, because the processor has no
virtualisation or the firmware has it off, downloaded files open without a
container, as your other files do.

## From the Flatpak machine

Before, every Flatpak app ran in one shared machine, `flatpak`. A PC
that updates from such an image still has it. At an administrator's next
sign-in, `losos-flatpak-leave-machine` starts it once more and brings its
contents to the host:

- The apps are installed again from Flathub. They are not copied, because
  their launchers would run on the host, and nothing in a machine is trusted
  with that. Any that Flathub no longer has are listed in
  `~/.local/state/losos/flatpak-not-on-flathub`.
- Each app's data goes to `~/.var/app`, along with the permissions you
  changed. Data the host already had for the app moves to `~/.var/app.before`.
- Files in the machine's home folder go to `~/From the Flatpak machine`.

The machine then leaves the Machines app, but its disk stays in
`/var/lib/libvirt/images` until you delete it. If the machine is running at sign-in, or
Flathub does not answer, all of this waits for the next one, and the machine
is left as it is.

If the network goes away half way, your data still comes over. The apps that
could not be installed are listed in
`~/.local/state/losos/flatpak-not-installed` and tried again at every later
sign-in, until each is installed or turns out to be gone from Flathub. If you
have Flathub disabled, that is all of them, and they come once you enable it.

## Testing

`tools/app-machine-test/run` installs GNOME Calculator from Flathub and
opens it from its launcher. It tries the window, over Wayland and over X11,
the clipboard, a file dialog, sound and the network, and checks what the app
may not reach. A small app then tries pipes, a terminal and a launcher that
is killed. All of that is tried both in a machine and without one.
`.github/workflows/app-machines.yml` runs it on a runner with KVM.
`nixos/tests/flatpak-apps.nix` opens an app the way the image does, and
`nixos/tests/flatpak-leave-machine.nix` moves apps out of a stand-in for the
Flatpak machine. `nixos/tests/flatpak-leave-offline.nix` tries the same without
a network and with one that goes away, and needs no virtual machine.
