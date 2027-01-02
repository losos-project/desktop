# The derisk session

`derisk session` runs the desktop. On the bare seat it drives the display
itself, and inside another X11 or Wayland session it opens as a window. This
page says how it works with systemd and D-Bus.
[Locking and logging in](derisk-lock-and-login.md) covers the lock screen, idle
times and the display manager.

## Monitors

Each monitor shows a workspace of its own, and the desktop goes on from one to
the next. The top bar, menus, dialogs and the command palette are on the main
monitor: the computer's own screen until another is chosen. A window dragged
over the edge moves to the other monitor.

![The Desktop page of Settings: a map of the monitors, the resolution, the layout, the gaps and the number of workspaces](images/monitors-settings.png)

Settings › Desktop has a map of the monitors at the top. Dragging one, or moving
it with the arrow keys, puts it where the real one stands; monitors always
touch, so one dropped elsewhere goes to the nearest place that does. A click
picks the monitor the rows below are about: its resolution and refresh rate,
out of those the monitor says it has, whether it is used, and whether it is the
main one. All of them can show the same picture instead.

A new resolution or refresh rate, and turning a monitor on or off, go back after
15 seconds unless they are kept, so that a picture nobody can see does not stay.
The session goes back by itself after 20 seconds if Settings stops first.

What is chosen is kept in `settings.conf` for each monitor, by the maker, model
and serial number it gives, and is back when it is plugged in again, on any
connector:

```ini
monitors.mirror = false
monitors.monitor = 3840x2160@59.997 1920,0 main DEL DELL U2720Q 8ABC123
monitors.monitor = - 0,960 on eDP-1
```

After the resolution and place (`-` where nobody chose) comes `main`, `on` or
`off`, then the monitor. The lock screen covers every monitor; the login screen,
the setup and the installer show the same picture on all.

## Apps run as units

Each launch is a transient user service `app-derisk-<app>@<n>.service` in
`app-graphical.slice` (`systemd-run --user`, `Type=exec`, `ExitType=cgroup`),
following the systemd desktop-environment conventions, so every app gets its own
cgroup, resource accounting and journal stream.

## Focus boost

The focused app's unit gets more CPU and IO weight (`systemd::FocusBoost`, with
the unit found from the client's cgroup via `systemd::unit_of_pid`; called by
the compositor host on focus changes).

## Flatpak apps open ahead of time

A Flatpak app needs from half a second to some seconds to its first window. So
on LosOS the session opens up to 16 ahead of time (`flatpak run --ready`), the
ones used last first, keeps their windows to itself, and freezes each app's unit
once it has drawn. Opening one lets it go on and shows its window at once. The
first eight keep their memory as it is, and zswap compresses that of the others.
Without zswap or swap only eight wait. The least wanted end when memory runs
short, and all do in low power mode. Settings › Desktop turns it off, and the
list is `$XDG_STATE_HOME/derisk/used-apps`.

## Focus mode

A window whose app's desktop entry is in the category `Game`, `3DGraphics`,
`Engineering`, `AudioVideoEditing`, `Sequencer` or `Midi` asks
[GameMode](https://github.com/FeralInteractive/gamemode) for focus on behalf of
its process (`RegisterGameByPID`), and gives it up when that process's last
window closes. On LosOS, GameMode's start and end scripts freeze the session's
and the system's background work and thaw it afterwards. Without GameMode on the
session bus nothing happens. [Focus mode](focus-mode.md) says what waits.

While a window fills the screen, derisk has `derisk-fullscreen.target` up
(`crates/derisk-session/src/background.rs`), from three seconds after it does
until no window does, you search, or the screen locks. It tells systemd from a
thread of its own. What is to be paused meanwhile binds to that target, as
`losos-fullscreen.service` does ([Focus mode](focus-mode.md#a-fullscreen-window)).
derisk itself opens no more apps ahead of time then, and does not look for failed
units or sweep files.

## Session target

`derisk-session.target` binds `graphical-session.target` and pulls in XDG
autostart; the compositor exports `WAYLAND_DISPLAY` and friends to the user
manager and D-Bus activation environment first (`systemd::session_start_argv`).

## Socket-activated agent

Without a desktop, `derisk-agent.socket` listens on
`$XDG_RUNTIME_DIR/derisk/agent.sock` (mode 0600) and starts
`derisk-agent.service` (`Type=notify`, watchdog, hardening) on demand. A
`derisk session` serves that socket itself against the live desktop, so it stops
the headless agent first and the socket unit conflicts with
`derisk-session.target`.

## Readiness, watchdog and logs

Readiness, status, watchdog keep-alives and stopping are reported to the service
manager; logs are `tracing` events, which go to the journal with structured
fields through tracing-journald (stderr where no journal is running). `RUST_LOG`
filters them, `info` and up by default.

## logind

Lock, suspend, hibernate, log out, reboot and power off from the command
palette, assistant or agents, acting on this session (`XDG_SESSION_ID`): Log out
ends the logind session, not just the target. If logind refuses, as it does
while firmware is being written, a notification says so.

## Notifications

With `--execute` the session owns `org.freedesktop.Notifications` on the session
bus (spec 1.2, unless another server such as mako already does) and draws
notifications as cards in the top-right corner under the top bar, newest first,
five at most: the app, the summary, a few lines of body, a progress bar for the
`value` hint, the action buttons and a ×. Clicking the card invokes the
`default` action. A card leaves the screen after its timeout, 5 seconds when the
app leaves it to the server; one sent with a timeout of 0, or critical urgency,
stays until the app closes it or the person dismisses it, and replacing it
updates the card in place, which is how Danube shows a download's progress.

A notification whose card left the screen waits in the
[command palette](command-palette.md)'s "Notification centre" until the person
opens or dismisses it or the app closes it, and only then does the app get
`NotificationClosed`. derisk keeps the last 100 of them, in memory, so they are
gone after logging out. One sent with the `transient` hint is not kept: it
closes with its card. When the program that sent one has left the bus, its
actions go, and opening the notification opens the app.

"Hide banners" (do not disturb) hides only the ones that would expire by
themselves. A sandboxed app can replace or close only its own. Notifications
play no sound yet.

## Menus

The top bar shows the menus of the window with the keyboard, and the command
palette searches them. They are in the middle of the bar, and only while the
pointer is on it, one of them is open, or the keys walk the bar (Super+B). On a
display with a notch, half of them go on each side. Displays do not report a
notch, so LosOS Desktop [looks it up](notch.md) once. derisk reads its width from
the file that `$DERISK_NOTCH` names, unless one is set under Settings, Top bar,
Notch (`top_bar.notch`).

![The top bar over Files with its menus shown. The Window menu is open, with the shortcut of each entry](images/top-bar-menus.png)

They come from three places:

- **Apps on mcsapi**, which are all of derisk's, send them over Wayland
  (`mcsapi_global_menu_v1`). A sandboxed app needs no permission for it, and
  reaches only its own menus.
- **Qt, KDE and GTK apps** publish theirs on the session bus
  (`com.canonical.dbusmenu` and `org.gtk.Menus`) and then draw none in the
  window. The session reads them with `--execute`. A menu counts only if the
  process or the Flatpak that owns the window owns it.
- **Windows of other systems** send theirs through the [agent
  socket](agent-protocol.md), see [app windows](app-windows.md).

Apps on Firefox's engine, such as LibreWolf, Firefox and Thunderbird, hide their
menus until Alt is pressed. They publish them like Qt's apps do, but only with
two settings on and a library that their Flatpaks lack. LosOS Desktop's
[launcher](flatpak-apps.md#menus-hidden-behind-alt) adds both, so the menus are
in the top bar from the app's first start, and Alt shows no second bar in the
window.

Chromium and Chrome publish theirs by themselves when they run on Wayland.

An app that publishes no menus keeps its own in its window. These are GTK apps
with a menu button in their header bar, GTK 3 apps that hide a menu bar of their
own until Alt is pressed, Java apps, Electron apps on Wayland, and apps that run
in a Linux microVM.

A Flatpak of a Qt app, of LibreOffice or of an app on Firefox's engine needs
`--talk-name=com.canonical.AppMenu.Registrar`. LosOS Desktop gives it to every
Flatpak.

## Calendar

A click on the date and time opens a month. A dot under a day stands for a
calendar with an event on it, and below the month are the chosen day's events,
in the computer's time zone. The arrow keys choose a day, Page Up and Page Down
a month, and Home goes back to today.

![The calendar under the date and time: January 2027, with the 2nd marked as today, and Add calendar below it](images/top-bar-calendar.png)

The calendars are `.ics` files and iCal links, which most calendar services
give for each calendar. Add them in Settings, under Calendars, or open an
`.ics` file or a `webcal:` link, which opens that page. Repeating events, moved
and cancelled dates and the calendar's own time zones are followed. Events
cannot be changed here.

A link is fetched again when the calendar opens and its copy is older than 15
minutes, and never in between. The list and the copies are kept in
`$XDG_DATA_HOME/derisk/calendars`, which only their owner can read, so the
calendar also opens without a network.

## Tray icons

With `--execute` the session owns `org.kde.StatusNotifierWatcher` on the session
bus (unless another watcher already does) and shows the icons apps register
there in the top bar: Qt's, Electron's, and those of `libayatana-appindicator`,
which GTK and Tauri apps use. A click activates the app, or opens its menu if it
has only that; a right click opens the menu, which comes over
`com.canonical.dbusmenu`. For 5 seconds after a click the app may bring a window
forward, which otherwise only the app with the keyboard may. Every icon is
reduced to its shape and drawn in the bar's text colour, which is moved towards
black or white until it has a contrast of 4.5 to 1 with the bar, and with the
wallpaper where that shows through. A sandboxed app's icon file is read in the
app's own file system. A Flatpak needs
`--talk-name=org.kde.StatusNotifierWatcher`.

## Indicators

An indicator is an icon beside the clock for something that is so now, and its
drawing follows the state. A click says what it stands for, and picking that
opens the page about it. These come with the system:

| Indicator | Shows while | Opens |
| --------- | ----------- | ----- |
| `system-update` | a system update downloads, with the percentage | Settings, System |
| `update-confirmed` | the system that runs is [older than one that ran here before](releases.md#knowing-that-a-release-is-the-newest), or hasn't been confirmed as the newest for a week | Settings, System |
| `app-updates` | updates of apps download, with the percentage | the Store, Installed |
| `schizo` | [Schizo mode](schizo-mode.md) is on: connecting with Tor's percentage, connected, or not connected | Settings, Network |

`losos.indicators` (`nixos/modules/indicators.nix`) adds one for any unit of the
system, without a change to derisk:

```nix
losos.indicators.backup = {
  units = [ "backup.service" ];
  states = [
    {
      status = "Copying";
      label = "Backing up";
      svg = ./backup.svg;
    }
  ];
  opens = {
    app = "org.derisk.settings";
    action = "backups";
  };
};
```

derisk shows it while the unit runs and its status, which `systemctl status`
prints too, starts with that word. The percentage comes from the status, as in
`Copying photos (45% complete).`, and `{percent}` in the SVG stands for it. The
bar takes only the SVG's shape and draws it in its own text colour. Without a
`label` the icon says what the status does. systemd takes a status only from a
unit with `NotifyAccess=`, from `systemd-notify --status=`.

A program that is no unit registers its icon
[on the agent socket](agent-protocol.md#icons-in-the-top-bar). The Store does so
for the updates that it makes itself.

## Failed units

Failed user units show in the top bar and overview with restart and reset
actions.

## Options and commands

```console
$ derisk do open files and snap it right   # natural language, from any terminal
$ derisk send '{"method":"state"}'           # raw agent protocol
```

Session options: `--launch <app>` (repeatable), `--size WxH`, `--socket PATH`,
`--reduced-motion`, and `--execute` to launch apps as systemd units and run
logind session operations.

```console
$ derisk demo          # headless walkthrough: tiling, drag-to-snap, snap assist, assistant, startup animation, UI render
$ derisk ask <text>    # how the assistant interprets a request
$ derisk agent [--socket PATH | --socket-activated] [--execute]
```

Without `--execute` the agent only simulates: launched apps appear as windows in
the headless shell. With `--execute`, effects run through systemd (launches,
session operations, unit restarts) and are logged to the journal.

## Installing the units by hand

`nix build` puts these files in place. After `cargo install`:

```console
$ cargo install --path crates/derisk
$ cp crates/derisk/data/systemd/user/* crates/derisk-portal/data/systemd/user/* ~/.config/systemd/user/
$ systemctl --user daemon-reload
$ systemctl --user start derisk-agent.socket   # headless only; a session serves the socket itself
$ sudo install -m644 crates/derisk/data/pam.d/derisk /etc/pam.d/derisk   # for the lock screen
$ sudo install -m644 crates/derisk/data/pam.d/derisk-fingerprint /etc/pam.d/   # the lock screen's fingerprint reader (fprintd)
$ sudo install -m644 crates/derisk/data/pam.d/derisk-login crates/derisk/data/pam.d/derisk-greeter /etc/pam.d/   # for the display manager
```

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
