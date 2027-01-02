# The portal machine

Apps ask the desktop for some things through portals: a file to open, a
place to save one, a yes or no, a screenshot, a new wallpaper. The dialog
that answers sees the person's files, their names, folders and pictures,
and some of what a file chooser does with them, such as reading a picture
to show it, is code that parses what someone else made. On a PC those
dialogs run in sys-portal, a machine of their own with no network card.
That holds for the host's apps and for the apps in every machine,
Flatpak's among them. A plain question, such as whether an app may use the
camera, shows none of that, so the session on the host asks it in
[its own prompt](portal-backends.md#the-questions).

sys-portal is a small NixOS machine booted from the host's store, like
the other [service machines](hypervisor.md#lososs-own-machines), and hidden from
the Machines app. Its dialogs are derisk's own, with
[Files as the file picker](portal-backends.md#the-file-picker), and they show on
the desktop as windows like any machine's. Its questions go to the prompt of
the session on the host, but for one with a password field, which the host
refuses.

## How a request gets there

1. An app asks xdg-desktop-portal, on the host or in its machine, as it
   always does.
2. For the portals with a dialog, the backend is `losos-portal forward`.
   It hands the request to the host's relay, over a socket on the host and
   over vsock from a machine.
3. The relay, `losos-portal-relay.service`, knows which machine asks from
   its vsock address. On the host it takes requests only
   from the person whose session is in front. It passes the request on to
   sys-portal, and starts that first if it is not running.
4. In sys-portal, `losos-portal serve` puts the request to derisk's
   backend. When a machine asks, every dialog says which one,
   before the app's name or in its title, as in `work: org.example.App`.

An app in a machine gets a screenshot only when the person frames it,
or agrees to one of the whole screen, and changes the wallpaper only
when they agree, each time. The machine's own frontend may have asked
already, and may remember a yes for the app, but the host cannot take a
machine's word for that. So the first screenshot of such an app can ask
twice. A machine can make only a picture it sent the wallpaper, not one
of the person's.

The other portals stay where they were. Some have no dialog, as the theme and
which apps run in the background. The rest have one that needs what sys-portal
lacks: the printers, the apps that can open a file, or the compositor for
screen sharing. derisk draws those on the host, or in the machine that asks.

## Files

sys-portal runs for the person in front. When they sign in, the relay hands
it their home and the folder their drives are mounted in, at the same paths
as on the host. A file picked for an app on the host is just that file.

Each of the two folders is served by a virtiofsd that runs as the person
(`losos-portal-home@` and `losos-portal-media@`), and that stops with the
machine. They go into the running machine as a network card would, through
QEMU's monitor. The machine makes the person's account once it has both.

So sys-portal can read and change everything in that home, and counts as
the person. What it protects is the host and the other people on it.

A machine sees none of the host's files. When the person picks a file
for an app in a machine, the relay records that the machine may have it,
and the machine's backend copies it in before the app hears of it. The
app gets the copy. Whenever the app saves the copy, it is written back to
the file on the host. A file picked in a save dialog is written to the
place picked the same way. A machine can fetch and write only the files
picked for it, and the relay does both as the person, so the kernel checks
their own access. What one person picked for a machine counts only while
that person is in front, and only for that machine: the relay knows it by
its UUID, so a new machine under an old name starts with nothing.

A file opened with **Open read-only** on can be read by the
machine and not written back. The last pick of a file counts, so an app that
could write it before can't after that. When an app saves several files at once, the
dialog asks only for the folder, so the names a machine gives for them must
be plain names of files that are not hidden, or the request is refused. A
machine cannot choose the folder a dialog opens in.

A folder picked for an app in a machine is copied in whole, and it goes
back the same way. A file the app saves or adds anywhere in the copy is
written to the same place in the host's folder, and a file it removes is
removed there. The relay lets the machine write only under that folder,
and a link in the folder that leads out of it does not count as under it.

A machine `losos-machine` made for one person, such as their Agent machine, says so in
its definition (`<pm:person>`). The relay answers it only while
that person is the one in front.

A screenshot, and the picture of the person an app may ask for with their
name, are copied in too, and never written back.

A picture an app in a machine makes the wallpaper goes the other way:
the relay copies it to `~/.cache/losos-portal/uploads` on the host, where
derisk takes it from. It takes up to 256 MiB, and keeps only the last
picture of each machine.

A machine can have 16 requests at the relay at once, which leaves room for
the host's own and the other machines'.

## When it runs

sys-portal starts with the PC, right after the login screen, and stays up. A
dialog doesn't wait for it to boot, and no idle time stops it.

Nobody's home is open before they sign in, so it starts with nobody's folders
and no account. The relay listens to logind:

- When someone signs in, it hands the machine their folders.
- When they sign out, it ends the machine at once, as it has nothing to save,
  and starts it again with nobody's.
  Their home can be closed then, and nothing of theirs is left in it.
- When someone else comes to the front while they are still signed in, the
  machine starts again for the one in front. If a dialog is open then, it waits
  for that person's first request.

If it has stopped for another reason, it starts again when someone signs in or
out, or at the next request.

It has 768 MiB at most, and gives the host back what it frees, which leaves about
250 MiB before anyone signs in.

On a PC without KVM, such as a virtual machine, it is emulated, and booting it
keeps two processors busy for many minutes. There it starts at the first request
(`losos-portal-early.service`).

Starting an app asks nothing of it: the frontend reads the backend's properties
from `forward`. A screenshot asks the host's session for the screen through the
relay, so the machine never holds more than the one picture.

## The pieces

| Piece | Where |
| --- | --- |
| The machine | `nixos/guest/portal.nix` |
| The relay and the host's backend | `nixos/modules/portal-machine.nix`, `portal-backend.nix` |
| Every machine's backend | `nixos/guest/common.nix` |
| The program | `src/losos-portal` |

[Portal backends](portal-backends.md) says how the frontend chooses a backend,
what each portal needs, and how to add one to sys-portal.
