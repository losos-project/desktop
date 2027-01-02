# Portal backends

Notes on the
[For Desktop Developers](https://flatpak.github.io/xdg-desktop-portal/docs/for-desktop-developers.html)
section of the xdg-desktop-portal documentation, and what each part means for
LosOS Desktop. [The portal machine](portal-machine.md) says how sys-portal
works. This page is for changing it, or adding a portal to it.

Checked on 25 December 2026 against xdg-desktop-portal `383383e` (23.0
development), this repository at `b85e0dc` and derisk at `8fe8c53`.

> [!NOTE]
> The image ships xdg-desktop-portal 1.22.1 and xdg-desktop-portal-gtk 1.15.3.
> Where 23.0 differs from them, this page says so.

## Frontend and backend

| | Does | On LosOS |
| --- | --- | --- |
| Frontend, `xdg-desktop-portal` | takes the app's call, checks it, looks up permissions, registers files in the document portal | one on the host, one in each guest that has portals |
| Backend, `org.freedesktop.impl.portal.*` | shows the dialog, uses what only the session has | `losos`, `derisk`, `gtk`, `wlr`, `gnome-keyring` |

- Apps in a sandbox can't call a backend. Only the frontend does.
- derisk's backend refuses every caller that doesn't own the frontend's name,
  `org.freedesktop.portal.Desktop`. In sys-portal `losos-portal serve` is the
  one that asks, so it owns that name there.
- One session can use several backends, chosen per interface.
- Upstream trusts everything in the session behind the frontend. LosOS can't
  do that for a machine: its frontend is as untrusted as the app. The relay
  has to identify the machine itself and ask the person again.

## Registering a backend

A backend needs three things:

1. A program D-Bus can start, which owns the backend's bus name and serves its
   interfaces at `/org/freedesktop/portal/desktop`.
2. A `.portal` file in `share/xdg-desktop-portal/portals`.
3. A `portals.conf` entry that selects it.

`nixos/modules/portal-backend.nix` does the first two for `losos`:

```ini
[portal]
DBusName=org.freedesktop.impl.portal.desktop.losos
Interfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.Access;org.freedesktop.impl.portal.Account;org.freedesktop.impl.portal.Screenshot;org.freedesktop.impl.portal.Wallpaper;
```

`UseIn=` is deprecated. Upstream still suggests it for old systems. LosOS sets
the configuration itself and doesn't need it.

## Selecting a backend

Files are searched in this order:

1. `$XDG_CONFIG_HOME`, by default `~/.config`
2. each of `$XDG_CONFIG_DIRS`, by default `/etc/xdg`
3. `/etc`
4. `$XDG_DATA_HOME`, by default `~/.local/share` (not recommended)
5. each of `$XDG_DATA_DIRS`, by default `/usr/local/share:/usr/share`
6. the data directory set at build time

In each, under `xdg-desktop-portal/`, the frontend tries
`<desktop>-portals.conf` for every name in `XDG_CURRENT_DESKTOP`, in lower
case, then `portals.conf`. It uses the first it finds in that directory.

```ini
[preferred]
default=gtk
org.freedesktop.impl.portal.FileChooser=losos
org.freedesktop.impl.portal.Settings=derisk;gtk
```

- A value is a list of backends in order of preference.
- `none` turns the portal off. `*` takes the first backend by name.
- `Settings` is the one interface where the frontend asks every listed backend
  and not only the first.

**A `default` hides later files.** For each file, the frontend tries the
interface's own key, then `default`, and only then the next file.
`portal-machine.nix` sets `default = [ "gtk" ]` in `/etc/xdg`. So a line added
to derisk's own `derisk-portals.conf` has no effect on LosOS for any interface
GTK also serves. Add it to `portal-machine.nix` as well.

## derisk's backend

`xdg-desktop-portal-derisk` (`crates/derisk-portal`, on
[ashpd](https://github.com/bilelmoussaoui/ashpd)'s backend traits) is the
xdg-desktop-portal backend for a derisk session. It serves what only the session
knows, and every portal with a dialog but screen sharing's. GTK draws none.
`crates/derisk-portal/data/portal/derisk-portals.conf` leaves the portals without
a dialog (notifications, mail, lockdown) to the GTK backend:

| Portal | What it does |
| --- | --- |
| Settings | `org.freedesktop.appearance` from the published `theme.json`, so GTK 4, Qt, Firefox and Electron apps follow dark mode and the accent, live |
| FileChooser | [Files as the file picker](#the-file-picker), for every file an app opens or saves |
| Screenshot | The whole screen from the compositor, or an area the person frames, secrets [blacked out](screenshots.md), over the agent socket, saved to Pictures/Screenshots. The color of a pixel they point at |
| Wallpaper | Sets a picture as the background through `settings.conf`, which the session reloads |
| Access, Account | [A question](#the-questions): whether an app may do something, and the name and account it gets |
| AppChooser | The apps that can open a file, to pick one |
| DynamicLauncher | The name and the picture of an app to add, such as a web page's |
| Print | [The print dialog](#printing) |
| Background | Which apps have windows, over the agent socket; apps running without one are allowed for that run and nothing is stored |
| Inhibit | An app that asks for the screen to stay on keeps it on, and one that asks the machine not to sleep holds logind's weak `sleep` lock, so the person can still suspend. Logging out and switching users are only ever the person's doing, so nothing is held for those |
| ScreenCast | Not derisk's: `derisk-portals.conf` gives it to [xdg-desktop-portal-wlr](derisk-windows.md#screen-sharing) |

xdg-desktop-portal asks before a non-interactive screenshot or a wallpaper
without a preview. The interactive and preview cases are the backend's to
confirm, and it asks as for the others.

An app outside a sandbox keeps the screen on through
`org.freedesktop.ScreenSaver` on the session bus, which `derisk session` serves
and the Inhibit portal uses. While an app asks, the session neither dims, locks
nor suspends for want of use, and the top bar shows it. It ends when the app
says so, leaves the bus, or the person locks the screen. Before the machine
sleeps the session still locks.

### The questions

The session asks them in the prompt it already has for polkit, for sharing the
screen and for an app that stopped responding: over the darkened screen, and
drawn by the compositor itself. No app can draw over it or press its own "Allow".
The backend sends the question to the agent socket
(`{"method":"question","question":{…}}`, `crates/derisk-dialogs`), and the answer
comes back as an event on the same connection. Several questions wait their turn,
and while the screen is locked all of them wait.

sys-portal has no session of its own. `losos-portal agent` there passes a
question to the relay, which hands it to the session on the host. The host
refuses one with a password field, for in this prompt the person trusts that the
host asks. Where no session answers, the same dialog comes up in a window of
`derisk-gpui`, which the backend starts beside itself. The dialogs that are more
than a question, **Open with** and the print dialog, always are such windows.
`$DERISK_PORTAL_DIALOG` names another program for them: it reads the request from
its standard input and writes the answer to its standard output, each a line of
JSON.

Enter does nothing until the person has moved to a button with Tab, so that
someone who is typing when a question opens gives nothing away. Escape says no.
A question that the app withdraws closes.

### Passwords

The keyring (gnome-keyring) and GPG (`pinentry-gnome3`) don't ask for a password
themselves. They call `org.gnome.keyring.SystemPrompter` on the session bus,
which is gcr's GTK program on other systems and derisk's portal here. The
password goes back encrypted, as gcr does it (`crates/derisk-secret-exchange`).
The session asks for it in its own prompt, as for any other question. In a
password field Enter does say yes. One program asks at a time, and the next
one waits.

### Printing

The print dialog lists the printers that CUPS knows and those that printer
discovery finds on the network. It offers what the chosen one can do, such as
paper, colour and both sides, and for any of them the copies, a part of the
pages, the order they come in and how many go on a sheet. **PDF file** saves the
document in a place picked in Files. The backend hands the document to CUPS with
`lp`. An app that asked once may print that one document within five minutes, and
has to ask again after that.

Apps in Flatpak get this dialog, and so do GTK's outside it: GTK 4's ask the
portals by themselves, and the session sets `GTK_USE_PORTAL=1` for GTK 3's. An
app that draws a print dialog of its own, as Qt's do outside Flatpak, keeps it.

### The file picker

Files is also the desktop's file picker, as GNOME's file manager is GNOME's. An
app that asks for a file through the portal gets a window of Files, with the
same sidebar, listing, sorting, address box and keys, and a row at the bottom
for what the app asks:

- It opens one file or several, chooses one folder or several, and saves a
  file, or several at once in a folder.
- Only the kinds of files the app can use are listed, by name or by type, and a
  box under the listing switches between the kinds. A file whose name tells no
  type counts as text if it reads as text.
- **Open read-only** keeps the app from changing what it opens. Other questions
  of the app, such as an encoding, are beside it.
- Saving selects the name without its ending, and asks before it replaces a
  file. Several files saved at once never replace one: a name that is taken
  gets a number.
- It opens in the folder the app names, or else where something was picked
  last, which it keeps in `~/.local/state/derisk/picked-folder`.

derisk's backend runs it as `derisk-gpui choose`, writes the request to its
standard input and reads the answer from its standard output, each a line of
JSON (`crates/derisk-file-choice`). `derisk-gpui` is the same program as Files,
so there is one file manager to keep up, not two.

### Installing it

Install `crates/derisk-portal/data/portal/derisk.portal` to
`share/xdg-desktop-portal/portals`, `derisk-portals.conf` to
`share/xdg-desktop-portal`, the D-Bus service to `share/dbus-1/services` and the
unit to `share/systemd/user`, with `Exec=` and `ExecStart=` made absolute;
`nix build` does.

On LosOS, [the portal machine](portal-machine.md) shows some of these dialogs
instead, as the table under
[Every backend interface](#every-backend-interface) says. Paths in this section
are in derisk's repository.

## A portal of LosOS's own

The frontend serves only the interfaces it was built with, so a new one can't
be added with a backend. [The package portal](packages.md) is a service of its
own instead, `org.freedesktop.portal.losos.Packages`. Flatpak lets every app
call names under `org.freedesktop.portal`. Such a service does the frontend's
work itself: it finds out which app asks, makes the `Request` object, and
calls the backend `losos` for the dialog.

## Session environment

D-Bus or systemd starts the frontend and backends, so they get the activation
environment and not the shell's or the compositor's. These have to be passed on:
`DISPLAY`, `PATH`, `WAYLAND_DISPLAY`, `XAUTHORITY`, `XDG_CURRENT_DESKTOP` and
`XDG_DATA_DIRS`.

- The desktop sets `XDG_CURRENT_DESKTOP`, ships a matching configuration file
  and depends on the backends that file names.
- In sys-portal, `DefaultEnvironment` in `nixos/guest/portal.nix` sets
  `WAYLAND_DISPLAY` and `XDG_CURRENT_DESKTOP`.
- A wrong `XDG_CURRENT_DESKTOP` gives no error. The desktop's file is skipped
  and another backend may answer, so check it first when the wrong dialog opens.

## Requests and sessions

**Request.** The frontend sends an object path, `handle`, with the call. The
backend exports `org.freedesktop.impl.portal.Request` there while the dialog is
open. `Close()` must close the dialog.

- 1.22.1 sends `Close` at once. If the object isn't there yet, the app gets
  the error and its request stays open.
- 23.0 adds version 2, with a `Created` signal sent once the object can take
  calls. For a backend without it, the frontend polls the path for up to 30
  seconds before it sends a `Close`.

`losos-portal` reports version 2. `forward` exports the object before it
reads the next message, so a `Close` always finds it, and sends `Created`.
GTK's and derisk's backends never send `Created`, and export theirs only once
they show the dialog, which can be long after the call when sys-portal is still
starting. So `serve` repeats a `Close` until the backend takes it or answers
the request.

**Inhibit.** The request stays open for as long as the app needs it, and
`Close` ends it. derisk's backend keeps the screen on through
`org.freedesktop.ScreenSaver`, which derisk's session serves to apps outside a
sandbox as well: the screen then neither dims nor locks for want of use, and
the top bar shows that an app keeps it on. Once the person locks the screen,
the usual times count again. Against sleep it takes logind's weak lock, so the
person can still suspend. Logout and user switch are never
blocked, because only the person does either.

**Session.** ScreenCast, RemoteDesktop, InputCapture, GlobalShortcuts and
Inhibit's monitor keep a `Session` object across several calls. It has
`Close()` and `Closed`, and in 23.0 `Created`.

**Response.** Most methods return `(u response, a{sv} results)`: 0 for done, 1
for cancelled by the person, 2 for ended another way.

## What the machine boundary changes

| In the D-Bus call | Across machines | Now |
| --- | --- | --- |
| `handle` | names an object on another bus | `serve` makes its own path, and `Close` crosses as a `close` frame |
| `parent_window` | names a surface on another display | emptied, so dialogs are separate windows |
| `app_id` | is only the machine's word | shown after the machine's name, which the host knows |
| `file://` results | name a path the app can't open | FileChooser, Screenshot and Account results are copied in and the URI rewritten |
| paths in options | could point the dialog anywhere | `current_folder` and `current_file` are dropped, suggested names must be plain |
| file descriptors (`h`) | can't cross vsock | not carried. The wire format has a signature and bytes, 4 MiB a frame |
| signals and sessions | need a connection back | not carried. One call, one answer |
| `activation_token` | belongs to another compositor connection | not handled |
| properties | reading one would ask sys-portal at every start of an app | `forward` answers them itself |

## Every backend interface

"Host" is the backend selected for the host's apps, in `portal-machine.nix` and,
for Secret, `flatpak-apps.nix`. "Move" is whether the dialog could run in
sys-portal.

| Interface | For | Host | Move |
| --- | --- | --- | --- |
| Access | a yes or no question, with optional choices | derisk | done, for apps in machines |
| Account | user ID, name and picture | derisk | done, for apps in machines |
| FileChooser | `OpenFile`, `SaveFile`, `SaveFiles` | losos | done |
| Screenshot | `Screenshot`, `PickColor` | losos | done. The screen or an area of it, for sys-portal can't tell where a window is |
| Wallpaper | `SetWallpaperURI` | losos | done |
| DynamicLauncher | confirm a launcher's name and icon | derisk | best candidate: a dialog that shows an app's picture |
| Usb | choose which devices an app may open | none | dialog only. The device goes through [peripherals](peripherals.md) |
| AppChooser | choose an app to open something | derisk | no: it needs the asking side's list of apps |
| Email | compose with recipients and attachments | gtk | no: it starts a mail app |
| Print | `PreparePrint`, then `Print` with a descriptor | derisk | no: it needs printers, and sys-portal has no network |
| Secret | write an app's master secret to a descriptor | gnome-keyring | no: the keyring is the session's |
| Notification | add and remove, with an action signal | gtk | no: no dialog |
| Inhibit | block logout, user switch, suspend or idle | derisk, for suspend and idle | no: session state |
| Lockdown | switches that disable printing, camera, location and more | gtk | no: no dialog |
| Settings | colour scheme, accent, contrast, reduced motion, button placement | derisk, gtk | no: no dialog |
| Background | which apps have windows, and whether one may stay running | derisk | no: the compositor knows |
| ScreenCast | choose a screen or window, returns PipeWire streams | wlr | no: compositor and PipeWire |
| RemoteDesktop | inject input, by calls or a libei descriptor | none | no: compositor |
| InputCapture | take input at screen edges | none | no: compositor |
| Clipboard | clipboard for RemoteDesktop and InputCapture sessions | none | no: compositor |
| GlobalShortcuts | bind shortcuts, signal when pressed | none | no: compositor |
| PermissionStore | the table of remembered answers | not chosen here | no: each frontend has its own |
| Request, Session | shared objects, above | every backend | |
| experimental.Credential | passkeys and security keys, not in 1.22.1 | none | wait: the interface may still change |

FileChooser rules to keep when changing the copy step:

- Every result is a `file://` URI. Drop any that can't be made into one.
- `SaveFile` returns exactly one URI.
- `SaveFiles` returns one URI per name, in the order asked. The names may
  change to avoid overwriting a file.
- `writable` is false when it is missing. `grants.rs` takes a missing one as
  true, because one rule covers opening and saving. derisk's backend always
  sends it, so this makes no difference today.

## Gaps

These come from reading the code and have not been reproduced in a running
system.

The change that adds one ticks it and leaves it here.

On the host, a backend for:

- [ ] GlobalShortcuts
- [ ] RemoteDesktop
- [ ] InputCapture
- [ ] Clipboard
- [ ] Usb
- [ ] experimental.Credential

In a machine, `guest/common.nix` has `losos`, derisk's for the dialogs that need
the machine's own apps and files, and GTK's. The Agent machine has only `losos`,
on purpose. Missing besides those above:

- [ ] ScreenCast
- [ ] Background
- [ ] Secret
- [ ] Inhibit. GTK's backend passes it to a session service no guest has, so it
      does nothing.

## Adding a portal to sys-portal

Check the method's arguments first. `Question::prepare` replaces field 0 with
its own handle and empties field 2 when it is a string, taking it for
`parent_window`. That is wrong for these:

| Method | Field 1 | Field 2 | What goes wrong |
| --- | --- | --- | --- |
| `Usb.AcquireDevices` | `parent_window` | `app_id` | the app's name is lost and the window handle kept |
| `Background.NotifyBackground` | `app_id` | `name` | the app's name is lost |
| `CreateSession` in ScreenCast, RemoteDesktop and GlobalShortcuts | `session_handle` | `app_id` | the app's name is lost and the session handle isn't rewritten |
| `AppChooser.UpdateChoices` | `choices` | | field 0 gets a new handle, so it no longer names the open dialog |

Then:

- [ ] It shows a dialog, and needs no compositor, PipeWire, network or list of
      installed apps.
- [ ] It passes no file descriptor, or the wire format has a way to send its
      contents.
- [ ] `lib.rs`: add it to `PORTALS` with the backend that answers it.
- [ ] `question.rs`: put the machine's name where the dialog shows it, and
      refuse or drop every option a machine shouldn't set.
- [ ] `handover.rs`: copy each file named in the request or the result.
      `grants.rs`: let the machine fetch the ones in the result.
- [ ] `describe.rs`: report its version and other properties.
- [ ] `portal-backend.nix`: add it to `Interfaces=`.
- [ ] Select `losos` for it in `portal-machine.nix`, `guest/common.nix` and
      `guest/agent.nix`.
- [ ] `nixos/tests/portal-stand-in.py` and `portal-machine.nix`: test it from
      the host, from a machine, and cancelled during boot.
- [ ] Update [The portal machine](portal-machine.md).

## Sources

- [Writing a New Backend](https://flatpak.github.io/xdg-desktop-portal/docs/writing-a-new-backend.html)
- [Configuration File](https://flatpak.github.io/xdg-desktop-portal/docs/configuration-file.html)
  and [portals.conf](https://flatpak.github.io/xdg-desktop-portal/docs/portals.conf.html)
- [System Integration](https://flatpak.github.io/xdg-desktop-portal/docs/system-integration.html)
- [Backend D-Bus Interfaces](https://flatpak.github.io/xdg-desktop-portal/docs/impl-dbus-interfaces.html)
- The frontend's source, for how files combine and how it waits for a request:
  `desktop-portal/xdp-portal-config.c` and `xdp-request-dex.c` in 23.0,
  `src/xdp-portal-config.c` and `src/xdp-request.c` in 1.22.1
