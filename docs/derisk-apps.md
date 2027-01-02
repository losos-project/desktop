# derisk's apps

Each app has its logic in a crate without a user interface, with its own tests,
and an ID under `org.derisk.*`. `derisk-gpui` draws them all in one frame
(`derisk_gpui_kit::frame`): pages in a sidebar (folded away in a narrow window), a
header, and what is on the page straight on the window's background, all
coloured from the theme's tokens, so a theme restyles them together. Only a
warning has a frame.

Each entry of a sidebar has an icon from Papirus in the colour of the text, and a
system's logo is drawn without its colours (`Glyphs::entry`). An app does not
write its own name above its pages, because the top bar shows it.

What an app can do is in its menus, which [the top bar
shows](derisk-session.md#menus) while the app has the keyboard. On a desktop that
shows no menus they are a bar in the app's window, except in the Terminal, which
then has only its keys. A right click offers the same actions. A page keeps the
button for its main step, such as Install in the Store. An app that searches or
opens a path has one box for it, over the page, and asks in a dialog before
something is lost.

`derisk-apps` lists them with their names, icons and `.desktop` files, which is
what the palette and `derisk launch` read.

## Files

`derisk-files`. Places, back/forward/up, sort, filter, hidden files, new
folder/file, rename (never overwrites), copy/cut/paste with `name (copy).ext` on
clashes, the freedesktop.org trash, and `xdg-open`. The same actions are in the
menus and in a right click, on an entry or beside them. Each file has the
[icon of its type](icon-theme.md#files). The drives, memory cards and
network shares under `/run/media/<user>` are places too, and on LosOS each has
an Eject button (`losos-files eject`, `losos-shares eject`). The computer's own
drives that are not open, such as a second disk or another system's partition,
are listed below them there, and a click opens one (`losos-files open`). An
encrypted one asks for its password first.

![Files in the Documents folder, with the menu of one file open: Open with, Rename, Cut, Copy, Paste and Move to trash](images/files.png)

## Settings

`derisk-settings`. Dark/light, accent, text size, reduced motion, window corners
and shadows, wallpaper, the top bar's position, auto-hide, notch and contents,
the [calendars](derisk-session.md#calendar) the clock opens,
[monitors](derisk-session.md#monitors), layout, gaps, workspaces,
[printers](peripherals.md#printers-on-the-network), input, shortcuts,
notifications, and power, saved to `$XDG_CONFIG_HOME/derisk/settings.conf`.
`Settings::theme()` gives the shell its colors. The [keyboard layouts](keyboard.md) are the whole system's, saved
with `localectl`.

A page fills the window. Every switch, choice, slider and state is at the right
edge, on the row of its name. What can be done with a thing, such as **Forget**
for a Bluetooth device, is folded under its name until you press it. The other
apps do the same.

## Text Editor

`derisk-editor`. UTF-8 files up to 8 MiB, atomic saves that keep permissions,
line/column. The box over the text opens the path you type in it, and any other
text is something to find: the header says how often it is there. Replace and
Save as are dialogs, and so is the question before unsaved changes are lost.

## Image Viewer

`derisk-viewer`. Screenshots, photos and other pictures (PNG, JPEG, WebP, GIF,
SVG, BMP, TIFF, ICO, Netpbm, QOI), and the rest of their folder with Previous,
Next or the arrow keys. Zoom from the View menu, with `+` and `-` or Ctrl and the
wheel, `1` for the actual size and `0` to fit; drag to move around. Without a
file it opens the newest screenshot, and so does the button on a screenshot's
notification.

## System Monitor

`derisk-monitor`. CPU graph, memory, swap, load, uptime, and a sortable,
filterable process table with End process (Delete) for your own processes, from `/proc`.

## Calculator

`derisk-calculator`. Expressions with precedence, `^`, `%`, functions, `pi`,
`e`, `ans`, and history.

![Calculator, with the keys on the left and the history on the right, where 128*3.5 gave 448](images/calculator.png)

## Machines

`derisk-machines`. Hidden unless `machines.show` is on (Settings, System). The
virtual machines apps run in, each in its label's colour: make one from a
template the OS ships (through `losos-machine create`), start, shut down, force
off and remove them, see whether each is starting, running, off or failed, open
the apps a machine has, choose the machine apps you launch open in
(`machines.open_apps_in` in `settings.conf`; derisk's own apps stay on the
host).

## Store

`derisk-store`. The apps of every remote flatpak has (it asks flatpak which
there are and where their catalogues are), sorted into categories and their
sections from everything their AppStream data says (categories, additional
categories, keywords, name and summary), searched, and installed, updated,
opened and removed through flatpak. The front page leads with the updates
waiting, your apps' release notes and then the newest release notes of all. An
installed app that no catalogue lists is shown with the name and icon it brings
itself.

## Compatibility

`derisk-guests`. The apps of other systems, each opened as a window of its own
(`org.derisk.compatibility`). It lists the systems whose app support this
computer has, and gives each a page: its state with Start and Stop, its setup,
and its apps. macOS has one entry for both of its systems, and the page's Version
picks which. Android, Windows, macOS (or PureDarwin in its place), Ubuntu and
Fedora run in virtual machines of the person's own; iOS, iPadOS, watchOS, tvOS,
HomeView and macOS 27 run without one, and their apps open on the system's own
screen. The systems themselves are the OS's: LosOS's `android-app-support`,
`windows-app-support` and the others like them download, set up and run each,
and this crate asks them for the status (`windows-app-support status`: the
state, and during the setup what is under way and its percentage) and the app
list. Nothing is downloaded before the person presses Set up. Where the status
has a question, such as what Apple's licence allows, the page shows it with its
answers and hands the one pressed back ([the question](apple-systems.md#the-question)).
The machines the
person made in Machines are listed below the systems while Settings shows the
machines, each with its state, Start or Shut down, what it is and its apps;
making, changing and removing them stays in Machines.
`derisk launch org.derisk.compatibility --action windows` opens a system's page,
and so does the name the system's own app had before (`org.derisk.windows`),
which Settings still keeps its graphics card switch under.

## GPUI

`derisk-gpui` draws the core apps with [GPUI](https://www.gpui.rs), each a
Wayland client of its own in the desktop theme that follows theme changes while
running. It draws the login screen, the lock screen, the installer and the
first-boot setup too, so `derisk` needs the `derisk-gpui` binary beside it.

```console
$ cargo build -p derisk-gpui --features gpui
$ cargo run -p derisk-gpui --features gpui -- org.derisk.calculator
$ cargo run -p derisk-gpui --features gpui -- org.derisk.editor notes.txt
```

The top bar, the overview, the palette, the dialogs and the notifications are
GPUI windows inside the compositor. The shell paints what is around them on
mcsapi's canvas: borders, shadows, the wallpaper and the startup animation.

GPUI panels and overlays run as the compositor's runtime clients: it starts them
on a private connection and places their windows by the role given on the
command line, which a client cannot choose for itself. Panels keep windows out
of their strip; an overlay covers the screen and takes every key. Both come back
if they exit.

```console
$ derisk session --runtime panel:bottom:48 "my-gpui-dock"
$ derisk session --runtime overlay "my-gpui-launcher"
```

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
