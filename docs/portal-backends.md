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
| `app_id` | is only the machine's word | shown after the machine's name, which comes from libvirt |
| `file://` results | name a path the app can't open | FileChooser and Screenshot results are copied in and the URI rewritten |
| paths in options | could point the dialog anywhere | `current_folder` and `current_file` are dropped, suggested names must be plain |
| file descriptors (`h`) | can't cross vsock | not carried. The wire format has a signature and bytes, 4 MiB a frame |
| signals and sessions | need a connection back | not carried. One call, one answer |
| `activation_token` | belongs to another compositor connection | not handled |
| properties | reading one would boot sys-portal | `forward` answers them itself |

## Every backend interface

"Host" is the backend selected for the host's apps, in `portal-machine.nix` and,
for Secret, `flatpak-apps.nix`. "Move" is whether the dialog could run in
sys-portal.

| Interface | For | Host | Move |
| --- | --- | --- | --- |
| Access | a yes or no question, with optional choices | losos | done |
| Account | user ID, name and picture | losos | done, but see [Gaps](#gaps) |
| FileChooser | `OpenFile`, `SaveFile`, `SaveFiles` | losos | done |
| Screenshot | `Screenshot`, `PickColor` | losos | done, at version 2 |
| Wallpaper | `SetWallpaperURI` | losos | done |
| DynamicLauncher | confirm a launcher's name and icon | gtk | best candidate: a dialog that shows an app's picture |
| Usb | choose which devices an app may open | none | dialog only. The device goes through [peripherals](peripherals.md) |
| AppChooser | choose an app to open something | gtk | no: it needs the asking side's list of apps |
| Email | compose with recipients and attachments | gtk | no: it starts a mail app |
| Print | `PreparePrint`, then `Print` with a descriptor | gtk | no: it needs printers, and sys-portal has no network |
| Secret | write an app's master secret to a descriptor | gnome-keyring | no: the keyring is the session's |
| Notification | add and remove, with an action signal | gtk | no: no dialog |
| Inhibit | block logout, user switch, suspend or idle | gtk, but it does nothing, see [Gaps](#gaps) | no: session state |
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
  true, because one rule covers opening and saving. GTK's backend always sends
  it, so this makes no difference today.

## Gaps

Gaps 1 to 7 come from reading the code and have not been reproduced in a
running system. Gap 8 has, with derisk's backend on a session bus of its own.

1. **A cancelled request can leave its dialog open.** There are two places:
   - `serve` passes `Close` to the backend on a second thread, while the first
     is still making the call. If the app cancels while sys-portal boots, the
     `close` frame is already waiting, and `Close` can arrive before GTK or
     derisk has exported the object. The error is ignored and the dialog opens.
     Neither backend sends `Created`, so retry until the object exists or the
     call returns.
   - `forward` adds a request to `running` only after it has sent it to the
     relay, which for a wallpaper is after the picture is uploaded. A `Close`
     before that gets a normal reply and does nothing. Add it to `running`
     before the thread starts.
2. **`forward` says every request object exists.** It answers
   `Properties.GetAll` on any path, so the poll in 23.0 succeeds at once.
   Return `UnknownObject` for a request path that isn't running, and send
   `Created` for one that is. Report `Request` version 2 only after that.
3. **Account's picture.** `image` is a host path, which an app in a machine
   can't open. `incoming()` handles only FileChooser and Screenshot, and the
   relay grants a machine only their files. Copy it like a screenshot,
   read-only.
4. **Screenshot is at version 2.** Version 3 adds `target` and the
   `AvailableTargets` property. derisk's backend already reports version 3,
   which its library sets, but it offers only the whole screen and doesn't read
   `target`. Moving up needs derisk to act on it, `describe.rs` to report both
   properties, and `question.rs` to keep `target`, because it replaces a
   machine's options with `interactive` alone.
5. **Inhibit does nothing.** GTK's backend passes it to
   `org.gnome.SessionManager` or `org.freedesktop.ScreenSaver`, and derisk
   serves neither. The app gets no error, and the screen can still blank. Only
   Wayland's idle inhibitor works. derisk needs an Inhibit backend of its own,
   selected in `portal-machine.nix`.
6. **No backend on the host** for GlobalShortcuts, RemoteDesktop, InputCapture,
   Clipboard, Usb and experimental.Credential.
7. **Fewer in a machine.** `guest/common.nix` has only `losos` and GTK's, so
   there is no ScreenCast, Background or Secret there either. The Agent machine
   has only `losos`, on purpose.
8. **Screenshots and wallpapers fail.** Since derisk moved to ashpd 0.14
   (derisk #220), its backend answers only the program that owns
   `org.freedesktop.portal.Desktop`. In sys-portal nothing owns that name, so
   derisk refuses `serve` with "caller is not authorized". `serve` stands in for
   the frontend there and should own the name.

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
