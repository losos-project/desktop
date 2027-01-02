# Flatpak apps

An app from Flathub or FlatPark is someone else's code. Each one runs under
Flatpak's own sandbox, on this computer's kernel and without a container
runtime, and gets less than Flatpak would let it have. Only
[what you downloaded](app-machines.md) opens in a container.

The image's `flatpak` command is `losos-app-machine`'s
(`src/losos-app-machine`), and `nixos/modules/flatpak-apps.nix` puts it in
the image. Flatpak writes that command into every launcher it makes, so the
app grid, the terminal, D-Bus and other programs all open an app the same way.

## How an app opens

1. `flatpak run <app>` asks Flatpak what the app may do, with your changes to
   its permissions applied.
2. It makes a network, a view of the mounts and shared memory for this run of
   the app alone (Linux namespaces), as you and without any privileges.
3. If the app may use the network, it starts `pasta`, which carries what the
   app sends.
4. There it runs Flatpak's own `flatpak run`, with options that take away
   what the table below lists.

Every other `flatpak` command, such as `install` or `list`, is Flatpak's own.
Pipes, terminals, Ctrl-C and the exit status are those of `flatpak run`. The
app ends when the launcher does. The launcher stays until the app's last
program has ended: VS Code's first one starts the rest and ends at once
(`src/losos-app-machine/src/keeper.rs`).

## What the app does not get

Whatever an app asks for, it has none of the first column:

| Taken | Why | What it has |
| --- | --- | --- |
| Your files | they are yours | file dialogs, the files you open with it, and [the folders you allow](flatpak-folders.md) |
| Programs that listen on this computer, such as a local model or a database | many trust whoever connects from the same computer | the internet and your local network, if it may use the network. DNS is 10.0.2.3, forwarded to resolved |
| Your own sound server, and the sound cards | [the server writes files and opens ports](app-machines.md#sound) | the sound server for apps, if it may use sound |
| The desktop's X server | its programs read each other's keys and windows | an X server of its own, if it knows X11. Its windows then cross through waypipe, as pixels |
| Services on the session bus | several start programs or hand out passwords | the portals, notifications, the tray, keeping the screen on, media keys, and names of its own that are none of the desktop's (`src/losos-app-machine/src/owned.rs`) |
| Services on the system bus | they manage the computer | nothing |
| `/dev`, KVM, game pads and USB devices | each is a way into the kernel | the graphics card, whether it asks for it or not, and an empty `/dev/input` if it looks for game pads |
| Memory for machine code of its own | attackers need it | its engine's interpreter. [Browsers, Java and Electron](jit.md) keep theirs |
| Your SSH and GPG agents, smart cards and CUPS | they act as you | the portals for printing and for its secret |
| The terminal's environment variables | they often have keys and passwords in them | the language, the time zone and what the desktop sets |

`src/losos-app-machine/src/limits.rs` has the options and
`src/losos-app-machine/src/inside.rs` what is hidden. An option you type
yourself, such as `flatpak run --device=input <app>`, counts more than these.

So does what you give an app for good. A few apps don't open without
something from the table:

| App | What it says | What gives it that |
| --- | --- | --- |
| Sober | your security policy may be preventing Sober from starting | `flatpak override --user --allow=devel org.vinegarhq.Sober` lets its programs look into each other |
| Hidamari | `ServiceUnknown` at `.login1` | `flatpak override --user --system-talk-name=org.freedesktop.login1 io.github.jeffshee.Hidamari` lets it hear when you sign out, and also restart or turn off the computer |

`flatpak override --user --reset <app>` takes it back.

Some apps start programs outside their sandbox with `flatpak-spawn --host`.
LosOS lets none of them, because such a program can do all that you can. These
apps close at once then:

| App | What it starts |
| --- | --- |
| Rio, Ashy Terminal and other terminals from Flathub | your shell. Use the terminal that LosOS has |
| Refine | a shell that says where GNOME's settings are |
| Kile | LaTeX and the other programs it works with |
| BootQt | `lsblk`, which lists the drives |

AntiMicroX closes at once too. It types and moves the pointer for the whole
computer, in every app's windows, and no app here may do that.

`flatpak override --user --nodevice=dri <app>` takes the graphics card away
from an app. It holds from the app's next start.

derisk's own apps are left out of this. They manage the computer, so the ones
the system installed from [the LosOS remote](flatpak-remote.md) run by
Flatpak's rules alone. The launcher goes by where an app came from, not by its
name.

## Menus hidden behind Alt

Firefox, LibreWolf, Thunderbird and other apps on Firefox's engine hide their
menu bar until Alt is pressed. The launcher moves it to
[the top bar](derisk-session.md#menus), from the app's first start on:

1. It knows the engine by `libxul.so`, and the app's name for itself by
   `application.ini` beside it (`src/losos-app-machine/src/menus.rs`).
2. It shows the app a folder of LosOS's at `/app/etc/<name>`, where the engine
   looks for the computer's settings (`src/losos-app-machine/src/graft.rs`).
   Only this run of the app has it. The installed app stays as it is.
3. In the folder are the two settings that hand the menus over, and the library
   that the engine does it with, `libdbusmenu` (`nixos/pkgs/app-menus.nix`).
   `LD_LIBRARY_PATH` tells the app where that is.

To have the menus in the window again, turn off
`widget.gtk.global-menu.wayland.enabled` in the app's `about:config` and start
it again. An app that came with settings in that folder keeps those, and its
menus stay in its window. So they do on a runtime older than freedesktop's
24.08, which is too old for the library.

## Finding devices on the network

An app that looks for a printer, a TV or a [LosOS box](losos-boxes.md) asks
everyone on the local network over mDNS. The answers would come from addresses
the app never wrote to, and `pasta` drops those. So the launcher answers
instead (`src/losos-app-machine/src/nearby.rs`):

1. It listens for mDNS questions inside the app's own network.
2. It asks this computer's resolved, which asks the local network.
3. It hands what resolved found to the app that asked.

![The LosOS app's first window, opened as a Flatpak. Under "On this network" it lists testbox.local, "Found on this network, v0.8.0".](images/flatpak-nearby.png)

Nothing on the local network gets a way to the app or to the launcher, and the
firewall lets in what it did before: mDNS for resolved, UDP port 5353.

| An app may ask for | What it gets |
| --- | --- |
| one kind of service, such as `_losos._tcp.local` | the services of that kind, with their addresses |
| one service, or a name ending in `.local` | its port and what it says of itself, or its addresses |
| the list of every kind of service there is | no answer |
| anything that isn't on the local network | no answer: that is what DNS is for |

An app without the network permission can't ask, and one that
[waits for you](#apps-that-wait-for-you) has no answer before you open it. An
app in [a container](app-machines.md) finds no devices, and neither does an app
that only asks over IPv6.

## Sandboxes within the app

Chromium's tabs, and what reads pictures for GNOME's apps, run in sandboxes of
their own, which Flatpak's portal starts for the app with the same options or
fewer permissions. The portal starts them through this launcher too, which
puts them into the network and the mounts of the app that asked. So a sandbox
never reaches more than its app does.

## An app's home folder

An app that asks for your home folder finds one of its own,
`~/.var/app/<app>/home`. If the app ran in a machine before, its home was
`~/.local/share/losos-app-machine/<app>`. The first time it opens without
one, what is there is copied over. Nothing that is in the new home already is
changed, and the old folder stays.

## Apps that wait for you

Most apps take from half a second to some seconds to their first window, and
nearly all of it is the app's own start. So the desktop opens Flatpak apps
ahead of time: the ones you used last, then the others, up to 16 of them, one
at a time and only while the computer has memory to spare:

1. After you sign in, and again some seconds after you close an app, the
   desktop runs `flatpak run --ready <app>`. The app starts as always, but
   the compositor keeps its window to itself.
2. Once the app has drawn, the desktop freezes its control group: the
   launcher, the app and all that runs beside it. It takes memory then and no
   processor time. Past the first eight, zswap compresses that memory.
3. When you open the app, the desktop lets it go on and shows the window that
   is drawn already.

An app does nothing on the network before you open it. With `--ready`, the
launcher stops `pasta`, which all of the app's traffic goes through, and
only then lets the app start. The desktop connects to
`$XDG_RUNTIME_DIR/losos-app-machine/waiting/<app>` when it shows the app, and
the launcher has `pasta` go on. What the app sent by then waits,
so an app that needs a server shows itself first and loads after.

The one that waits is thrown away and the app starts anew if it was updated
or its permissions changed since, or if it is opened another way: with a file,
with arguments or from a terminal. The desktop ends the ones that wait when
memory runs short, in low power mode, and when Settings › Desktop › Quick
apps is off. It also has none if Settings › Privacy does not remember what
you use, for it goes by the list in `~/.local/state/derisk/used-apps`.

## Tray icons

While updates of apps download, the top bar has
[an icon with the percentage](derisk-session.md#indicators) beside the clock.

An app that goes on without a window can put an icon in derisk's top bar, beside
the clock. A click does what the app has for it, and the other button opens its
menu; an app with only a menu opens that. For 5 seconds after a click the app may
bring a window forward.

derisk draws every icon in the bar's text colour, whatever its own colours are,
with a contrast of at least 4.5 to 1 with the bar.

The app has to say in its permissions that it talks to
`org.kde.StatusNotifierWatcher`. An icon of the older kind, which an X11 program
draws itself, is not shown.

## What this does not stop

The app runs on this computer's kernel, so a hole in the kernel that the app
can reach leads out of the sandbox. In [a container](app-machines.md) it would
first meet the container's own kernel. An app that uses X11 talks to an X server and to
waypipe, and those run as you, outside of Flatpak's sandbox.
