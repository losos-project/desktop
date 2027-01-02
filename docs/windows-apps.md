# Windows app support

Windows app support opens Windows apps in their own windows on the
desktop. Each person who opens it gets their own Windows, which sets itself
up the first time without asking anything. Windows' side is
`windows-app-server`, a Rust program of this repository that runs inside
Windows, and the desktop's side is [app windows](app-windows.md), which also
shows macOS's apps. It runs on x86-64 only, and it needs KVM.

## What runs where

| | |
| --- | --- |
| Windows | Windows 11, in [dockur/windows](https://github.com/dockur/windows)' QEMU, inside a container |
| The container | the person's own, in rootless Podman, its disk in `~/.local/share/windows-app-support` |
| What its apps draw with | [the PC's graphics card](windows-graphics.md), where it can |
| Each app's window | a Windows.Graphics.Capture stream, H.264 from OpenH264, sent by `windows-app-server` |
| Who shows them | `app-windows`, with the prefix `windows`, which writes an app grid entry for every Windows app |
| Who starts the container | the setup, with the person's own `podman` and `podman-compose`, never Docker |

dockur downloads Windows [from Microsoft](#where-windows-comes-from), in the
person's language, and installs it unattended with an answer file. At Windows' first
sign-in it runs `C:\OEM\install.bat`, which the setup put there with the
server and its token. The person's home is shared with Windows as a network
drive.

## Where Windows comes from

dockur asks Microsoft first, for the ISO its download page gives at that
moment. dockur carries no checksum for that one, so a newer Windows than it
knows installs as well: it is Microsoft's own over HTTPS. When Microsoft's
servers refuse, dockur goes on by itself, and the setup has it check each
file (`VERIFY=Y`) before anything is made of it:

1. the English ISO at a fixed address of Microsoft's, against the SHA-256 in dockur's
   image;
2. an installer from Microsoft's own catalogue, against the checksum in that
   catalogue, which is often a SHA-1. If Microsoft does not give the
   catalogue either, dockur asks worproject.com for one, and then the file is
   only as good as that site's word;
3. mirrors that are not Microsoft's, in English only, each against the
   SHA-256 in dockur's image. They are other Windows 11 ISOs than
   Microsoft's page gives, so the edition or its month can differ.

A file that fails its check is deleted and the next source is tried. When
none is left, the app says "All download methods failed for Windows 11!", and
**Try again** starts over. That is on purpose: a Windows nobody can vouch for
is not installed. The image itself is named by its digest
([What this trusts from outside](trust.md)).

## The first time

![The Windows page of Compatibility before it is set up: how much it downloads, how long it takes, the version, and the Set up button](images/compatibility-windows.png)

Windows is a page of [Compatibility](android-apps.md#the-first-time). For a
person with no Windows yet, **Set up** there starts their user unit `windows-app-support-setup` through
`windows-app-support`, from `nixos/pkgs/windows-app-support.nix`. The unit
supplies the answers dockur asks for:

- the Windows account is the person's user name, cut down to what Windows
  accepts, letters and digits up to 20 characters. Its password is random
  and nobody types it, because Windows signs in by itself and the server
  asks for a token instead;
- half the PC's memory, between 4 and 16 GiB, half its processors,
  between 2 and 8, and a 64 GiB disk;
- Windows in the person's language when dockur has it, English otherwise.

It writes a compose file and an `oem` folder under
`~/.local/state/windows-app-support`, then has podman-compose bring the container up.
The `oem` folder holds `install.bat`, `install-quiet.bat`, `windows-app-server.exe`, what
[draws with the graphics card](windows-graphics.md), and the token
in `~/.config/app-windows/windows/token`, which is the secret `app-windows`
and the server share. A notification says when Windows is ready, which takes
most of an hour. The setup carries on whether or not anything is open.

dockur's own image, about 200 MB, comes first, from `ghcr.io`, through
`losos-container-pull`. When the network goes away in the middle of it, the
setup waits up to half an hour for the network and then goes on. If it has to give up, the
notification says why ("There is no internet connection."), and the same
sentence is in `~/.local/state/windows-app-support/problem`. **Try
again** on the page starts over.

Windows itself, about 8.5 GB from Microsoft, is dockur's to download, inside
the container. Left alone, dockur throws away what has arrived when the
network goes away, turns to mirrors that are not Microsoft's, and stops with
the setup a few minutes later. So the setup mounts
`nixos/pkgs/container-download.nix` over dockur's `aria2c` and `wget`. It
runs a download again for as long as neither its host nor `ghcr.io` can be
reached, and the download goes on where it was. A download that fails with the
network there is run three times and then left to dockur, mirrors included.
A Windows that was set up before has no such mount and needs none.

All of it needs 30 GB of free space in the person's home: about 1 GB for the
container, 8.5 GB for Microsoft's ISO, which dockur keeps beside the disk, and
an estimated 20 GB for Windows itself. The 64 GiB disk is a sparse file that
grows as Windows writes. With less free, the setup stops before it downloads
anything and says how much there is, in the notification and in `problem`. It
does not ask this again of a person who has the container or a Windows disk.
Free space in the home is what counts, not on `/home`: homed allocates a home's
whole image when it opens it, so `/home` cannot run out underneath.

If something else fills the disk later, QEMU pauses Windows in the middle of the
write that did not fit, and nothing on Windows' disk is lost. The app's page
says that the disk is full. After some space is freed, **Try again** has Windows
go on from there.

The container runs in a systemd scope of its own, so it carries on when the
setup's unit ends, whether the setup is through or not. Podman starts
Windows again when it fails, five times at most, and the setup takes it for
over only once it has been down for half a minute.

A restart of the PC, or signing out, cuts a first setup off. It goes on by
itself at the next sign-in, through the `windows-app-support-resume` unit. A
download of the virtual machine or of Windows then starts from the beginning,
because dockur empties its folder for them at every start. If Windows' own
installer was running, the download is kept, but the installer may start over
with an empty disk. A setup that was stopped with **Stop**, or that gave
up with a message, waits for the person instead.

An idle PC does not suspend in the middle of it. The setup's unit wants
`losos-stay-awake@.service` (`nixos/modules/stay-awake.nix`), which holds
logind's lock against sleeping until the setup ends, for six hours at most.
The screen still dims and locks, and the person's own Suspend and the lid
still work. The setups of macOS, PureDarwin and Android hold the same lock.

At Windows' first sign-in `install.bat` copies the server and token into
`%ProgramData%\LosOS App Server`, lets the server's port through Windows'
firewall, and makes a scheduled task that starts the server at every
sign-in with the account's highest rights, so windows of programs that run
as administrator can be driven too. The server is a Windows-subsystem
program, so that task opens no console window. Only the copying is done in
the command prompt that Windows opens for `install.bat`. The rest is in
`install-quiet.bat`, which the server runs without a window
(`windows-app-server.exe quiet`), and whose output is in `install.log` beside
the server. It also installs what the apps
[draw with](windows-graphics.md). Run again, `install.bat` replaces what it
installed. The server's port is forwarded to `127.0.0.1:7181` on
this PC and nowhere else. macOS's container uses 7180.

Windows is ready when the server answers. Then `app-windows` lists every app
of Windows' Apps folder in the app grid and the palette, and each app's
window opens as a window of its own. Windows is not activated. It runs as
Windows does before a product key is entered, and a key can be entered in
Windows' own Settings.

## An interrupted Windows

dockur keeps a Windows across starts only once `windows.boot` is beside its
disk, and writes that file when its container stops in an orderly way.
Without it, the next start deletes the disk and installs Windows again. So
the setup runs `windows-app-support-keep` as soon as the server answers: it
writes the file and removes the ISO and `setup.img`, as dockur does. The
launcher does the same before starting a Windows that has answered before.

A Windows interrupted while it copies its files starts its installation
over. One stopped in an orderly way after that, but before it is ready, is
kept half-installed, and Windows' own setup goes on from there if it can.
Nothing here removes that disk, because it may hold the person's files.

## Its progress

The page shows the setup's four steps, what the one under way is
doing, and a percentage with a bar while something downloads. It asks
`windows-app-support status`, which prints a line of JSON:

```json
{"state":"setting-up","detail":"Downloading Windows 11","percent":45.5,"step":1,
 "steps":["Get the virtual machine","Download Windows","Prepare the installer","Install Windows"]}
```

The state is `unsupported`, `new`, `setting-up`, `failed`, `off`, `starting`
or `running`. `src/losos-app-support` works it out from what is there and
keeps no record of its own, so it is right after a restart too:

- the container image's download, from the size of the folder Podman pulls
  it through, against the size of the image this OS pins;
- Windows' own download and the installer's preparation, from the message
  dockur writes for its web page;
- the installation, from how much is on Windows' disk, because Windows'
  installer reports no percentage outside Windows. **Show screen** opens
  [its screen](#its-screen);
- a full disk, from QEMU's monitor, which says that the guest is paused, or
  from Podman, which can run nothing in the container by then, and `df`;
- running, only once `windows-app-server` answers `app-windows`' handshake.
  Podman accepts connections on the server's port as soon as the container
  starts, long before there is a Windows behind it.

`windows-app-support setup`, `start`, `stop` and `screen` are the page's
buttons. [macOS app support](macos-apps.md) has the same commands.

## Its screen

**Show screen** opens Windows' own screen in a window, with remote-viewer. The
same command, `losos-app-support windows screen`, works in a terminal. It
waits until the virtual machine runs, so while Windows still downloads, the
page in Compatibility is the place that shows how far it is.

The screen has no password, so it is not published on any port of this PC,
not even on 127.0.0.1, which every account here can reach. The viewer goes
inside the network that rootless Podman keeps for this person's containers
(`podman unshare --rootless-netns`) and connects to the container there.
Other accounts cannot enter that network. The person's own programs can, as
they can use the person's containers in any other way.

A container from an earlier version published its screen on a free port of
127.0.0.1. The next time it is started after having been stopped, it is made
again without that port. Windows' disk stays where it is, and Windows starts
from it. A container that is running keeps the port until then. So does one
whose Windows never finished installing, because a new container would start
that installation over and empty the disk.

## Networking

The container uses QEMU's user network. Only the server's port, 7180 inside
Windows and 7181 here, is bound on 127.0.0.1. Names Windows looks up go to
10.0.2.3, which pasta forwards to resolved on this PC; the guest still
cannot open 127.0.0.1.

## A new server

`app-windows` talks only to a server of its own protocol version. When the
image brings another server, opening a Windows app or pressing Start fills the `oem` folder
again and a notification asks for one thing in Windows. On
[its screen](#its-screen), run this as administrator:

```bat
\\host.lan\Data\.local\state\windows-app-support\oem\install.bat
```

It stops the old server, installs the new one and starts it.

## A slim Windows

Windows slims itself down the first time, with its own tools: the scripts
`slim-apps.ps1` and `slim.ps1` in `src/app-windows/windows-server/oem`. Everything
comes from Microsoft's own image, [as before](#where-windows-comes-from). Nobody
else's modified Windows is downloaded, which nobody could check.

They follow [tiny11](https://github.com/ntdevlabs/tiny11builder), except where it
goes further than a Windows for daily use can. tiny11 Core also takes out
Windows Update, Defender and the store of components, so it can never get a
security update or a new feature. LosOS keeps all three.

- **Removed:** the apps that come with Windows, such as Copilot, Outlook, Teams,
  Clipchamp, Xbox, News, Weather, Solitaire, To Do and Phone Link; OneDrive;
  Internet Explorer's parts, WordPad, handwriting, speech and fax; the copy of
  the installer for repairs; and what updates have replaced.
- **Switched off:** reading ahead (SysMain), the index for search, reports to
  Microsoft, advertising, widgets, Copilot, Recall, game recording,
  hibernation, results from the web in search, and Edge while it is closed.
- **Shared:** the processes that Windows' services run in, as on a PC with
  little memory. With more, Windows starts one for nearly every service.
- **Kept:** Windows Update, Defender, the Store and winget, Edge with WebView2,
  which many apps sign in with, Notepad, Paint, Calculator, Photos and Terminal.

Removing apps comes before the app server's first start, so they are never in the
app grid. The rest is a task, `LosOS Slim`, that goes on for some minutes while
Windows can be used. It runs at every sign-in until it is through: while an
update waits for a restart, Windows can't clean up old versions. Its log,
`slim.log` in `%ProgramData%\LosOS App Server`, says what Windows took before and
after.

An update that is installed can't be uninstalled after this. The Store has the
apps again, and `sfc` and `dism` work as in any Windows. A Windows that was set up
before this keeps its apps, as someone may use them. Running `install.bat` in it
again ([A new server](#a-new-server)) does the rest.

Once the PC uses more than 80% of its memory, Windows gives back what it does not
use itself, down to 3 GiB, and takes it again when there is room. A Windows
that was set up before this keeps all it was given while it is awake. With no
app open for five minutes, Windows [falls asleep](guest-sleep.md) and frees all of
it.

## The classic games

Windows 11 comes without the games of Windows 7, so Windows app support
adds them: Solitaire, Spider Solitaire, FreeCell, Hearts, Minesweeper,
Mahjong, Chess and Purble Place, and the multiplayer games beside them. They
come from [win7games.com](https://win7games.com)' package for Windows 11, and
show up in the app grid like every other app of the Start menu, each in
a window of its own.

`install-quiet.bat` makes a task, `LosOS Windows 7 Games`, that runs
`windows-server/oem/win7games.ps1` at every sign-in until it has worked,
without a PowerShell window.
The script downloads the package inside Windows, from the `win7games-4.3`
release of this project and, if that fails, from win7games.com, which
answers scripted downloads with a 403 and so is the second choice. It checks
the file against the SHA-256 written in the script, and refuses to unpack
anything else. It then runs the package's Inno Setup installer without a
window or a question, and writes `win7games.installed` into `%ProgramData%\LosOS App
Server`, which ends the retries. Its log is `win7games.log` beside it.

The games are Microsoft's and the package is win7games.com's, so neither is
in the image or this repository, as with Windows itself; the release holds
only a copy of that one file. A failed download only means no games yet: the
server does not wait for it. When the package changes, the pin changes with it, in a reviewed commit, and the
`windows` job of the app-windows workflow downloads and installs the pinned
package on a real Windows each time the script changes.

## Rootless only

A container owned by root would run with the whole system's privilege, so
root runs no containers:

- The app and its setup run as the person, with Podman's own commands, and
  podman-compose for the compose file. They never ask for root.
- The image's `podman` refuses root outside a user namespace. Root's Podman
  API socket, which NixOS would open to the `podman` group, is not started,
  as `nixos/modules/windows-apps.nix` sets up. Docker is not installed.

The containers belong to the person, in their own Podman store, and
`podman ps` in a terminal shows them.

Rootless Podman maps a container's users onto the person's subordinate
IDs. People here are systemd-homed users, made after the image was built. So
`/etc/subuid` and `/etc/subgid` give each UID in homed's range its own 65536
IDs by number, and both shadow and Podman look them up there.

## Programs from a file

Opening an `.exe`, `.msi` or `.msix` in Files, or from any app, asks you and
then opens it in Windows, as a double click there would
([Packages](packages.md)).

## Documents

A document opens in a Windows program when that is the app you chose for it
([Router](router.md)), and Windows' files are a folder in Files.

## Windows' apps

The server lists the Start menu's apps, so desktop programs and the Store's
apps appear together; the desktop programs have their icons, the Store's
apps do not yet. An app's windows come over [the app windows protocol](app-windows.md#what-happens-on-windows)
as H.264. They draw with the PC's graphics card
([Windows apps on the graphics card](windows-graphics.md)), or on the processor
where that does not work. OpenH264 encodes in software, and the host decodes with
FFmpeg, through VA-API where it has it. Windows should run at 100% scaling.

## Testing

`tools/ci-windows-install` runs the whole first time on a machine with KVM,
from the container to the server's first answer, with the image's own package
and user unit. `.github/workflows/windows-install.yml` runs it on a GitHub
runner every week, with Microsoft's 90-day evaluation of Windows 11 Enterprise
in place of Pro. It keeps the logs and pictures of Windows' screen, and nothing
of Windows itself.

Then `tools/windows-slim-test/run` checks that this Windows is slim and still
has its updates and Defender, fills the PC's memory to see Windows give some
back, waits for it to fall asleep, measures the memory that frees, and wakes it.

A run ends in one of three ways: Windows is set up, the setup is broken, or it
could not be tested. The last means that Microsoft refused the runner's
address, the network was gone or too slow, or the disk filled up. When dockur
turns to a mirror that is not Microsoft's, or from the evaluation to another
edition, the run stops there.

## What was here before

WinApps used to do this. A person installed Windows into a machine from the
Windows tools CD and then told WinApps its address, account and password by
hand. After that, WinBoat did the installing and showed each app as a
FreeRDP RemoteApp window, but it brought an Electron app, a Go guest server
and X11 windows with it, and none of it could be restyled or told what the
desktop wanted. A Windows machine made with `losos-machine create --system
windows` still works, with its screen in remote-viewer, as
[Windows](hypervisor.md#windows) describes. It just has no app windows.
