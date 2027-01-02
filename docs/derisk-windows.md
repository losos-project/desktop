# Windows in derisk

derisk tiles windows, and lets you float, snap and stack them. This page is
about where a new window goes, windows that come from a
[machine](hypervisor.md) or a sandbox, and what derisk does when an app or a
program asks for something.

## Where a new window goes

A new window gets a tile as long as every tile stays at least 400 x 300 pixels.
If one would be smaller, the new window floats instead, a little further down
and to the right of a floating window that is already in that place. It also
floats when another window is maximized or snapped to an edge. The first window
of a workspace always gets the whole of it.

![Three tiled windows: Calculator on the left, Text Editor and System Monitor one above the other on the right](images/tiled-windows.png)

Picking a tile, in the overview or with the keyboard, brings it in front of
maximized and snapped windows that hide all of it, and of windows that float
only because there was no room. Windows you made float yourself stay on top.

When you close or minimize a window, the keyboard goes to the window you used
before it.

## Fullscreen

F11 gives the window in use its whole monitor, and F11 again puts it back where
it was. The top bar and the dock go away meanwhile. It works in every app, also
in those of Windows, macOS, Android and the other systems, and in the viewer of
a whole machine. The desktop takes the key, so a browser does not switch twice. The
button in the window's menu, "make firefox fullscreen" in the palette and
Super+Down, which leaves it, do the same. Settings, Shortcuts has another key for
it.

An app may ask for it too, as a video player or a game does. A game that covers the
whole screen of Windows or macOS covers this one.

- Its dialogs and windows that you made float show over it.
- Another tile or snapped window that you pick puts the fullscreen window away
  until you pick that again.
- Windows it covers are told that nobody sees them (`suspended`), and stop
  drawing. One that a call shares goes on.
- The window of an untrusted machine keeps its colour around it, so that it cannot
  draw a desktop that passes for yours. It can only ask for your attention while
  another window has the keyboard.

After three seconds [background work waits](focus-mode.md#a-fullscreen-window).

## Machines in the palette

By default (`machines.show = false`) the machines are hidden: the palette offers
only the OS's own machines' apps by name, and there is no Machines app, no
overview card and no top-bar dot.

With `machines.show = true` (Settings, System, Virtual machines, "Show them") the
palette offers "Start web", "Shut down work" and each running machine's apps
("Foot in work", `plugins/palette/machines`), and the overview gets a Machines
card.

A machine the session starts for an app is shut down again once none of its
windows is left: two minutes after the last one closes, or after ten minutes if
it never opened one. The session leaves alone every machine started another way,
and every machine while `machines.show` is on.

A running machine with a screen of its own (one installing from a CD, or
Windows) has that screen shown in a remote-viewer window on the machine's own
socket, so it is framed in the machine's colour like its apps; closing it hides
it until the machine next starts or the palette's "Show work's screen" brings it
back. A Windows machine is not asked for its apps, which
[open another way](windows-apps.md), and a Linux guest that is not LosOS's
template lists and opens its apps once the LosOS tools CD's `setup.sh` has
installed `losos-guest-run` in `/usr/local/bin`.

Listing a machine's apps, showing its screen and stopping it all take a
connection that polkit gives an administrator outright and asks anyone else an
administrator's password for. The session asks polkit first
(`derisk_machines::Manager`) and does by itself only what brings up no dialog;
what a person presses may ask. When starting or shutting down a machine they
pressed for fails, a notification says why.

## Narrow screens

On a screen less than 600 logical pixels wide, one app fills the screen at a
time, and the top bar says only its name beside the clock and the status icons.
What the top bar has on a wide screen is in reach of a thumb instead, in three
buttons along the bottom edge:

- **Left:** the overview, with every window and workspace.
- **Middle:** the search.
- **Right:** the app's menus. Up to four of them also stand side by side above
  the buttons. More are folded into a panel, which is pulled up by its handle or
  opened with the button. Pulling it down, a press beside it or Escape folds it
  again. Super+B opens it from the keyboard.

Swiping in from the left or the right edge goes back. What covers the app goes
first: a question, the menus, the on-screen keyboard, the search, the overview.
After that the app goes back itself, with the item in its menus that has
Alt+Left, or with the keyboard's Back key if it has no menus that derisk can
read. An app with nowhere to go back to gives way to the overview. A
movement along the edge is not a swipe, so a scroll bar there still works.

Apps with a sidebar fold it away. The bar under the page has the name of the
page that is open, and a press on it opens the sidebar over the page, from the
left edge, with the last entries at the bottom. A list too long for the screen
scrolls. Picking an entry, a press beside the sidebar, Escape or a swipe back
folds it again.

Turning the display, or moving to a wider one, brings the menus back to the top
bar and the sidebars back beside their pages.

## Keep on top

Any window can be kept on top (Window › Keep on Top in the palette, "keep it on
top" to the assistant, or `{"action":"keep_on_top"}` from an agent), above every
window that is not, whichever has the keyboard.

## Windows of a red machine

A red machine's windows are untrusted, as in Qubes. They cannot be kept on top,
and when one asks to come forward (xdg-activation) it only asks for attention,
since the machine can produce the click its token stands for. Nor does one take
the keyboard, the front or the workspace by opening or by asking to be
maximised: it waits behind the other windows, with a chip in the top bar, until
you pick it. An app you open in the machine comes forward as anywhere else (the
first window within 20 seconds of its start), and so do windows it opens while
you are using one of that machine's. A video in a red machine does not hold off
the screen lock.

## Windows of a sandboxed app

A window from an app's own sandbox (Flatpak's, or the machine an app has to
itself, whose windows come through `waypipe --secctx`) goes by the app ID its
sandbox gave it, whatever the app calls itself, for its name, icon and
everything else that asks which app a window is. Like a red machine's, it cannot
take the desktop's shortcuts for itself
(`zwp_keyboard_shortcuts_inhibit_manager_v1`), which a virtual machine or remote
desktop viewer running on the host can.

## The clipboard

The clipboard is one for the whole desktop, unlike Qubes': Ctrl+C in one
machine's window and Ctrl+V in another's, or in a host app, the palette or a
core app, with no copy step between. What was copied stays after the window or
machine it came from goes, and only the window with the keyboard can read it
(mcsapi-compositor's `host/clipboard.rs`).

## Windows asking for attention

A window that rings the bell (`xdg_system_bell_v1`) or asks to come forward with
an activation token while the palette, a polkit prompt or a lock has the
keyboard gets its app's icon, ringed, in the top bar until it is focused, and
marks its workspace urgent for pagers. Otherwise an activation focuses it.

## Dialogs

A window that names a parent (`xdg_toplevel.set_parent`, or through
`xdg-foreign` as a portal's dialog does) floats centred on it instead of
taking a tile; a modal one (`xdg_dialog_v1`) takes its parent's focus and clicks
until it closes. A modal window without a parent, such as
[the file picker](portal-backends.md#the-file-picker), floats in the middle of
the desktop.

## Pagers

The open workspaces are listed through `ext_workspace_v1`, numbered as derisk
numbers them, and a pager can switch between them.

## Screen sharing

xdg-desktop-portal-wlr serves the ScreenCast portal over the compositor's
capture protocols, and asks which screen or window to share through
`derisk choose`, a dialog in the session that reads xdg-desktop-portal-wlr's
dmenu-style list on standard input and prints the line picked. Its config names
it: `[screencast]` `chooser_type=dmenu`, `chooser_cmd=derisk choose`.

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
