# App windows

App windows puts another system's apps on this desktop. Each of the
guest's apps gets an entry in the app grid and the palette, and each of its
windows opens as a window of its own here, beside the desktop's own. The
guest can be macOS in a machine or a Mac on the same network, or Windows in a
machine. All it needs is an app server that speaks the protocol below.

Its Rust crates are in `src/app-windows`:

| | |
| --- | --- |
| `protocol` | the messages both ends send, shared by every server and the client |
| `files` | the SFTP server that every guest's half has, for [Router](router.md#files), and its client |
| `server-core` | what every server does the same: connections, the token, clipboard and files |
| `machine` | both halves for a guest whose windows are Wayland's, which come through waypipe and not as pictures: [PureDarwin](macos-apps.md#its-apps-windows), [Ubuntu and Fedora](linux-apps.md#how-it-works) |
| `server` | `macos-app-server`, which runs inside macOS |
| `windows-server` | `windows-app-server`, which runs inside Windows |
| `client` | `app-windows`, which runs here and is in the image |
| `ffmpeg` | the client's calls to FFmpeg, and nothing else |
| `macos-calls` | `macos-app-server`'s calls to Apple's frameworks that Rust can't check, and nothing else |
| `windows-console` | `windows-app-server`'s calls about its console, and nothing else |

## What happens on the guest

`macos-app-server` is the guest's half for macOS. It lists the installed apps with their icons, skipping background
agents. It starts an app with `open -b`.

Every 100 ms it reads macOS's window list. Each app window gets a
ScreenCaptureKit stream of its own, which captures the window alone even
when another covers it on macOS's screen. VideoToolbox encodes each stream
to H.264, on the Mac's media engine where it has one and in software where
it has not. The encoder runs in real time with no reordered frames, so a
picture leaves the guest as soon as it is drawn. A window whose contents do
not change sends nothing.

A stream that starts on a still window, such as a menu, sometimes gives no
picture at all. When a window has none after 200 ms, the server asks macOS
for one screenshot of it and sends that, and asks again at growing intervals
until a picture comes. This needs macOS 14 or newer.

Menus, tooltips and panels that macOS draws as windows of their own are
sent as popups of the app's focused window, with their offset from it. So
is a sheet, such as a save dialog or Game Center's sign-in, which hangs
from its window's title bar: an untitled window centred inside one of its
app's windows. Popups and sheets are cut from macOS's screen with nothing
else in the picture, because ScreenCaptureKit's capture of one window alone
gives a sheet's window as well, squeezed into the sheet's size. The
Dock, the menu bar and the other parts of macOS's own screen are left out.

Input comes back as positions in a window and Linux key codes, and the
server posts it into macOS with CGEvent. Keys go by their place on the
keyboard, with the text the host's layout types with them, so a shortcut
works on any layout and a typed letter comes out as the person meant. A
key held down on the host repeats at the host's rate, marked as a repeat
the way macOS's own keyboard marks it.

Accessibility raises, resizes and closes windows, and reads the focused
app's menus, which it can also pick from. The clipboard's text goes both
ways, read from macOS twice a second.

macOS asks the person once to allow **Screen Recording** and
**Accessibility** for the server. Until both are allowed, the server tells
every client what is missing, and the client says so in its log.

The server listens on TCP port 7180 and lets in only a client that has
the token in `~/Library/Application Support/LosOS App Server/token`.

## What happens on Windows

`windows-app-server` is the same idea for Windows, and speaks the same
protocol, so everything else on this page works the same for it. It lists
the Start menu's apps (`Get-StartApps`), the desktop programs and the
Store's, with the desktop programs' icons, and starts an app the way the
Start menu does. An app that already has a window comes forward instead of
starting a second copy.

It has no unsafe code: every call into Windows goes through a crate that
wraps it safely (`windows-capture`, `uiautomation`, `enigo`, `clipboard-win`,
`winreg`, `windows-icons`, `windows-console`), and the crate forbids `unsafe`.
It is a Windows-subsystem program, so the task that starts it at sign-in
opens no console. When it is started from a terminal it attaches to that
console so `selftest` and `apps` still print.

It reads the window list through UI Automation, every 100 ms while someone
watches and every two seconds otherwise, as each reading is work for Windows'
Explorer too and keeps Windows from [sleeping](guest-sleep.md). A window is
shown when it is visible, not minimized, and not part of Windows' own screen
(the taskbar, the desktop, the Start menu) or of the server itself (its
process and the console it is attached to). Menus, tooltips and drop-down
lists are popups over the window of their app behind them. Each window gets
a Windows.Graphics.Capture session of its own, which captures the window
alone, whatever covers it and without its cursor. Direct3D 11 draws it on
the GPU or, in a machine with none, with WARP. OpenH264, compiled into the
program, codes it in software in its screen content mode, with no
reordering, so a picture leaves as soon as it is drawn.

Input goes in the way a keyboard and mouse would send it. The pointer goes
by position on Windows' screen. A key that types a character goes as that
character, whatever layout Windows has, and every other key goes by its
place on the keyboard, so shortcuts work on any layout. The server raises a
window before input meant for it, resizes and closes it through UI
Automation, and reads a menu bar from it as far as the program shows its
items there (a classic menu bar shows its titles only until a menu is
opened, so such a window has no global menu yet). The clipboard's text goes
both ways, and a file the host sends lands in Downloads and opens as a
double click would open it.

Windows asks nobody to allow capture or input, so the server never has
anything missing. It listens on TCP port 7180 and lets in only a client that
has the token in `%ProgramData%\LosOS App Server\token`. How it gets into
Windows is [Windows app support](windows-apps.md)'s part.

## What happens here

`app-windows` connects to the server and writes a desktop entry and a
128 px icon for each guest app into the person's own folders. An entry is
named `<prefix>.<app id>.desktop`, for example
`macos.com.apple.TextEdit.desktop`. Entries with the prefix whose app the
guest no longer lists are removed. The list is read again every five
minutes, so an app installed on the guest shows up on its own.

Each guest window becomes an xdg toplevel whose app id is the same
`<prefix>.<app id>`, so the desktop files it under that app's entry and
icon. Its pictures are decoded with FFmpeg, on the GPU through VA-API where
the host has it and on the processor otherwise. Each window decodes on a
thread of its own and keeps only its newest picture, so a slow window does
not hold up another. Pictures are shown at the guest window's size in this
desktop's logical pixels, whatever the guest's scale.

The guest decides how many windows it has and how big they are, so what they
may take here is limited. All of a guest's pictures together get 3 GiB of
memory: video waiting to be decoded, what the decoders keep, and the pictures
and buffers on screen. About ten 4K windows or three 8K ones can be drawn at
once in that, and more when they stand still. A picture that does not fit is
skipped, so its window keeps the one before until something is closed and it
is drawn again. At most 512 windows get pictures, at most 64 decode at a time,
and at most eight pictures are decoded at the same moment. The picture being
decoded is not in the 3 GiB, because its size is known only afterwards, and
neither is what a GPU's driver keeps for itself. A picture for a window that
has closed or never opened is dropped.

The guest draws its own title bar, so the windows have none here.
Dragging the guest's title bar moves the window on this desktop. A size the
desktop gives a window, when it tiles or maximizes it, is asked of the
guest. A window that does not take that size, as a dialog or Calculator
never does, keeps its shape in the middle of it, with black bars around
it, rather than being stretched. It is made smaller to fit a smaller size,
but never larger than macOS draws it, so its text stays sharp and the size
of the desktop's own. A click on a bar lands on the window's nearest
edge.

A guest's window that covers the guest's whole screen, as a game's or a film's
does, asks this desktop for [fullscreen](derisk-windows.md#fullscreen). Its size is
left alone then, and its picture is made larger to fill the screen. F11 is the
desktop's key and does not reach the guest. It makes any guest window
fullscreen here, and asks its size of the guest as a tile does.

Under derisk, a new window that would tile at a size other than its own
opens floating instead, and its tile's size is asked of macOS. The server
moves the window to the top left of macOS's screen first, so macOS does not
shrink the size to keep the window on screen, and asks twice, for apps that
take a new size in steps. Once macOS draws the window at that size, it is
tiled. A window macOS will not resize stays floating at its own size.

Under derisk, a guest window's menus go in the top bar and the palette,
through derisk's agent socket. A pick there goes back to the guest as the
item it names.

## Mac packages

A disk image (`.dmg`) or installer package (`.pkg`, `.mpkg`) that reaches
this desktop opens in macOS, as a double click would open it on a Mac: an
image is mounted and its window shown, a package starts Installer. Two ways
lead there:

- **Opening one in Files**, or from any app, which asks you first
  ([Packages](packages.md)). `macos-app-support send` hands it over.
- **Downloading one.** The `app-windows-downloads` user unit runs
  `app-windows watch ~/Downloads` for each person with a macOS guest, which
  is anyone with a token in `~/.config/app-windows/macos/`. It looks at the
  folder every two seconds and hands over each new package once its size has
  stopped changing, so a download still in progress is left alone. What was
  in the folder before it started stays where it is. A package that comes
  while macOS is off is handed over once it is up.

The file travels over the server's own connection, in pieces of 1 MiB, and
lands in Downloads on macOS under a name no other file there has. One that
does not arrive whole is removed there rather than left for someone to open.
The copy here stays where it was.

| Command | What it does |
| --- | --- |
| `app-windows show` | shows the guest's windows and keeps its apps listed, until the guest goes away |
| `app-windows apps` | lists the guest's apps here and prints them |
| `app-windows open ID` | starts an app, and runs `show` when nothing shows the guest yet; this is what an entry runs |
| `app-windows record SCRIPT OUT` | runs a test script with no screen, saving every picture |
| `app-windows replay FILE [SPEED]` | shows a recording's windows, timed as they came, and lists its apps |
| `app-windows send FILE...` | hands files to the guest, which opens them; this is what "Open in macOS" runs |
| `app-windows watch DIR [EXTENSION...]` | hands over each such file that lands in `DIR`, `dmg`, `pkg` and `mpkg` unless told |

`--server HOST:PORT` names the guest's server, and `--token-file` its
token, which by default is `~/.config/app-windows/<prefix>/token`.
`--prefix` sets what app ids start with (`macos`, `windows`), and `--name`
what the guest is called (`macOS`, `Windows`).

## The protocol

Every message is a little-endian 32-bit length, a type byte, and the rest
of the message. Control messages carry JSON. Video carries a fixed header
(window, width, height, a keyframe flag and the guest's time) and H.264 in
Annex B, which any decoder takes. The types are in
`src/app-windows/protocol/src/lib.rs`.

All of it is encrypted, in both directions. The two ends first run a Noise
handshake, `NNpsk0_25519_ChaChaPoly_SHA256`, keyed with the token's SHA-256
(`src/app-windows/protocol/src/secure.rs`). It succeeds only when both have
the same token, and the token itself never crosses the connection. Every
connection has keys of its own, so a recording of one stays closed even to
someone who learns the token later. This is version 2 of the protocol: a
server from before it does not answer the handshake and has to be updated
([Windows](windows-apps.md#a-new-server), [macOS](macos-apps.md#a-new-server)).

A client then says hello, and the server answers with its name, its system, how it encodes video and what it still needs allowed. Nothing
is captured until a client asks to watch windows. A client that falls
behind misses pictures rather than queueing them, and its next picture is a
keyframe.

A file goes as a start message with its name, size and whether to open it,
its bytes in pieces, and an end message, and the guest answers with where it
saved it. Nothing in the protocol is particular to macOS. Keys are Linux key codes,
which a guest maps to its own, and menus already have derisk's shape.

## How it is tested

`cargo test` covers the protocol, the desktop entries, the key tables,
the limits on a guest's pictures, recordings played back and the menus handed
to a stand-in derisk. The Nix build runs the same tests.

`.github/workflows/app-windows.yml` runs the whole path on GitHub's macOS
runners, which are Apple hardware, on Apple silicon and on Intel. There
`macos-app-server` runs inside macOS, and `app-windows record` drives it
from the same machine with the scripts in `src/app-windows/tests`. Those
scripts open TextEdit and Calculator. They type, pick menu items, copy and
paste, open a context menu, resize, hold a key and time how long a key
takes to show. Another downloads Rectangle's newest disk image into a
folder `app-windows watch` looks at, and sends an installer package built
with `pkgbuild`, then waits for the Finder and Installer windows they
open. A step fails when its picture, size, title, menus or
clipboard never comes. Each run keeps every picture, a report with frame
rates and key latency, and a recording, which `app-windows replay` shows on
a desktop.

The workflow's `windows` job builds `windows-app-server` on GitHub's
Windows runner and runs `windows-app-server selftest`, a client of its own:
it lists the apps, starts Notepad through the server, watches its window,
types into it and keeps the H.264 each window sent. The `windows-pictures`
job decodes those on Linux, so a run keeps each window's first picture as a
PNG. The Linux job type-checks and lints the server against the Windows APIs
too.

The same workflow's `losos-vm` job runs LosOS itself on those Macs: the
newest nightly image boots under QEMU, signs in, and fetches `app-windows`
from the runner (`src/app-windows/tests/losos-vm.sh` and `losos-vm.py`).
From inside LosOS it finds Chess through the palette, types into TextEdit,
works out a sum in Calculator, and downloads a disk image with curl and
sends it. Every step waits for the window or picture it expects, and the
job keeps pictures of both screens. The machines are the other way round
from a LosOS PC, where macOS would be the guest: Apple's licence lets macOS
run only on Apple hardware, so here the Mac is the host. The client and the
server see the same network connection either way.

## What it does not do yet

The change that finishes one of these ticks it, here and in
[What is not done](not-done.md), and leaves it there.

- [ ] Hand the GPU's own buffers to the compositor. Pictures reach it through
      shared memory, copied once from the decoder.
- [ ] Show the guest's pointer. It is always the arrow here, whatever macOS
      shows over a link or a text field.
- [ ] Pictures and files on the clipboard. Only text crosses.
- [ ] Drag and drop between the guest and this desktop.
- [ ] Open a package that was downloaded inside another machine. It stays in that
      machine, because only this desktop's own Files and Downloads hand packages
      to macOS.
- [ ] The guest's sound.
