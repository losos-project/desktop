# macOS app support

macOS app support puts a Mac's apps on this desktop. Each macOS app gets
an entry in the app grid and the palette, and each of its windows opens as
a window of its own here, beside the desktop's own. It does for macOS what
[Windows app support](windows-apps.md) does for Windows.

> [!IMPORTANT]
> Apple's licence lets macOS run only on Apple hardware, in a virtual
> machine or not. On a computer whose firmware does not say Apple made it,
> macOS app support asks before it does anything: use
> [PureDarwin](#puredarwin), which may run anywhere, or set up macOS all
> the same. The second breaks Apple's licence, and that is the person's own
> decision. Nothing of macOS is in the image: it downloads from Apple the
> first time.

## What happens the first time

macOS is a page of [Compatibility](android-apps.md#the-first-time). Its
**Version** is **15 for Intel**, which this page is about, or [27 for Apple
silicon](apple-systems.md).

![The macOS page of Compatibility before it is set up, with the versions 15 for Intel and 27 for Apple silicon to pick from and the Set up button](images/compatibility-macos.png)

**Set up** there starts the person's own `macos-app-support-setup` unit through
`macos-app-support`. On a computer that is not a Mac, the page first says what
Apple's licence allows and waits for **Use PureDarwin**, **Set up macOS anyway**
or **Cancel**. The answer is kept in `~/.local/state/macos-app-support`, so it
asks once. **Choose another system**, on the page while nothing runs, asks
again. Without KVM there is only PureDarwin to use. macOS that is started for
the first time elsewhere, such as from a `.dmg`, asks with a card, and closing
the card cancels ([how both work](apple-systems.md#the-question)).

For macOS, the unit then goes on:

1. It checks that the computer has KVM. In a virtual machine, that needs
   nested virtualisation turned on in the host.
2. It makes a token that the app server in macOS and `app-windows` here
   share, in `~/.config/app-windows/macos/token`.
3. It writes a container of the person's own, with
   [dockur/macos](https://github.com/dockur/macos) 3.12, and starts it
   with rootless Podman and podman-compose. Its disk is in
   `~/.local/share/macos-app-support`. It gets half the computer's memory
   (4 to 16 GB, or 8 at most on an AMD processor, where macOS's installer
   hangs with more) and half its processors (2, 4, 6 or 8).
4. dockur downloads macOS 15's recovery from Apple's servers and installs
   it. That takes most of an hour. A network that goes away in the middle of
   the download is waited for, [as Windows' is](windows-apps.md#the-first-time).
   The setup first checks that 35 GB are free in the person's home and
   otherwise says so before it downloads anything: an estimate for the
   container, Apple's recovery and installer, macOS, and the tools the app
   server is built with. A disk that fills later pauses macOS, [as it does
   Windows](windows-apps.md#the-first-time).
5. macOS's own screen opens in a window, for its Setup Assistant.

A setup that a restart or signing out cuts off goes on at the next sign-in,
[as Windows' does](windows-apps.md#the-first-time), and opens macOS's screen
again. If the recovery was still downloading, that starts over. macOS's disk
is kept as it was.

The page shows how far this is, with a percentage while something
downloads, and **Show screen** opens macOS's screen again
([how it knows](windows-apps.md#its-progress)).

If macOS shows a crossed-out circle with `support.apple.com/mac/startup`, its
kernel has not found the disk it starts from in time. It goes on looking
behind the sign, so the app says that this can take minutes and leaves macOS
alone. Once the sign has been up for half an hour, the app says that the setup
did not finish, and **Try again** restarts macOS. `losos-app-support` knows
the sign from a picture of macOS's screen, which it asks QEMU for and keeps
in memory only.

This has been seen where LosOS itself runs in a virtual machine, which the
makers of dockur/macos advise against. macOS keeps time by the processor's
clock (TSC) and takes its speed from QEMU. QEMU tells it only for a clock that
is marked as steady (`invtsc`), which a virtual machine seldom gets. LosOS
then gives QEMU the speed itself, in dockur's `CPU_FLAGS`
(`nixos/pkgs/macos-app-support-card.nix`). In libvirt and virt-manager,
`<cpu mode="host-passthrough" migratable="off"/>` passes the mark on too.

When the Setup Assistant is done, one command in macOS's Terminal
installs the app server:

```sh
sudo mount_9p shared && /Volumes/shared/install
```

The shared folder, `~/.local/state/macos-app-support/shared`, holds the
installer, the token and the source of `macos-app-server` from this image.
macOS can write to it, so the setup only ever moves finished files into it by
name, and keeps its own note of what is in there, `shared-from`, outside. The
setup empties the folder when the image brings another server, so it is no
place to keep files. The installer installs Apple's command
line tools and Rust if macOS lacks them, and builds the server. It then
starts the server at every login as a launch agent. macOS asks once to
allow Screen Recording and Accessibility for it.

Once the server answers on port 7180, the setup says macOS is ready, and
`app-windows` lists macOS's apps (see [App windows](app-windows.md)).

## A slim macOS

The first thing `install` does in a new macOS is to run
`src/app-windows/server/slim.sh`. macOS starts only from a system volume that
is as Apple signed it, so nothing can be taken out of macOS, and the versions
that others have cut down need that protection switched off. LosOS keeps
Apple's own, and switches off what works in the background for nobody:

- Spotlight's index, Time Machine and the file that hibernation would write,
- Siri, suggestions and Apple Intelligence, and the search for faces and
  objects in photos,
- widgets, Tips, Screen Time, Find My, Apple's advertising and its reports.

Spotlight then finds no files, and Siri does not answer. Apple's updates,
XProtect, the App Store, iCloud and the apps stay. `launchctl enable`, with
the names in the script, and `sudo mdutil -a -i on` turn things on again.

A macOS that was set up before this keeps everything it has.

## Every time after

macOS [stops](guest-sleep.md) when nobody has used it for five minutes.
`macos-app-support` starts the container if it has stopped, waits for the
server, and runs `app-windows show`. Each macOS app's entry runs
`macos-app-support open ID`, which does the same and then starts the app.
A `.dmg` or `.pkg` downloaded here opens in macOS
([Mac packages](app-windows.md#mac-packages)), and so does one opened in Files,
once you say yes ([Packages](packages.md)). [The
Store](store.md#apps-for-other-systems) downloads Homebrew's casks and opens
them the same way. For an app of the Mac App Store's, it opens the app's page in
macOS's own App Store. Apple may refuse to sign you in there, because the guest
is not a Mac, and LosOS does not give it a false serial number.

## A new server

`app-windows` talks only to a server of its own protocol version. When the
image brings another server, opening a macOS app or pressing Start fills the shared folder
again and a notification asks for the same command in macOS's Terminal as the
first time, which builds and starts the new one:

```sh
sudo mount_9p shared && /Volumes/shared/install
```

## Graphics

macOS draws in software, on QEMU's VMware adapter. dockur/macos 3.12, its
newest release, takes `GPU=Y`, but on a computer with an Intel or AMD
graphics card its QEMU then stops at once, so macOS never starts there. The
container therefore gets neither `GPU=Y` nor `/dev/dri`.

dockur's own source has [Reims vGPU](https://github.com/steelbrain/reims-vgpu)
since: macOS's own `AppleParavirtGPU` driver sends Metal, which the host runs
on its GPU through Vulkan. Once a release brings it,
`nixos/pkgs/macos-app-support-card.nix` switches it on with `reims = true`.
Podman cannot change the devices of a container that is made, so a stopped
one is made again before it next starts, with macOS's disk kept. A container
that an earlier image made with the card loses it that way.

The app server captures each window with ScreenCaptureKit and encodes it with
VideoToolbox, and `app-windows` decodes it here through VA-API where it can.

## Networking

The container uses QEMU's user network. Only the server's port, 7180, goes
into macOS, and it is bound here on 127.0.0.1, so nothing else on the
network reaches the server. Names macOS looks up go to 10.0.2.3, which
pasta forwards to resolved on this PC; the guest still cannot open
127.0.0.1. The token keeps out anything else on this
computer. macOS's screen is on no port here: its window reaches it inside
Podman's own network, [as Windows' does](windows-apps.md#its-screen), and a
container that still has the port is made again without it the same way, with
macOS's disk kept.

## PureDarwin

[PureDarwin](https://puredarwin.org/) is a free system built from Apple's
open-source Darwin, with frameworks of its own in place of Apple's. It is
not macOS: it runs a few unmodified Mac apps, Firefox among them, and larger
ones may not start. Its makers call it experimental and advise against
using it for anything that has to be secure or can't be lost.

Its apps are in the app grid, and each opens in windows of its own, as macOS'
do. The person's own `puredarwin.service` runs the machine:

1. The first time, it downloads PureDarwin's desktop image from its GitHub
   release, about 660 MB, and checks it against the checksum in
   `nixos/pkgs/puredarwin.nix`. It makes `~/.local/share/puredarwin/disk.img`
   from it, grown from 6 GB to 64 GB. The file takes up only what is used.
2. `puredarwin-predeploy` adds the parts that
   [show its apps](#its-apps-windows) to that disk. It does so again when a
   newer LosOS has newer ones. The rest of the disk stays PureDarwin's own.
3. QEMU runs it with half the computer's memory (2 to 8 GB) and half its
   processors (2 to 8), under KVM where there is one. Without KVM it is
   emulated and slow.
4. Its apps come into the app grid once it is up. Opening one starts the
   machine if it is off.

Compatibility's macOS page shows how much of the download is there and
whether PureDarwin is starting, running or off, with Start, Stop and Show
screen for it.

**Show screen**, or `puredarwin show`, opens PureDarwin's own desktop in a
window, where it asks the first time to choose a password for its account,
`user`. Nobody needs it to use the apps. Closing it leaves PureDarwin running, until it
[falls asleep](guest-sleep.md). Shut it down with **Stop**, with `puredarwin stop`, or by logging out. It reaches the network
through [passt](https://passt.top/), and nothing reaches it. It does not reach
the services this PC keeps to itself on 127.0.0.1, such as the assistant's
model; only its DNS questions go to the PC's own resolver. A service that
listens on all of the PC's addresses is still open to it, as to any program
here, because the firewall only stops other computers.

Mac apps go in the way they do on a Mac: download one in PureDarwin's
browser, open the `.dmg` or `.pkg`, and drag it to Applications. It is in the
app grid here within half a minute.

### Its apps' windows

PureDarwin's desktop is Wayland, as this one is, so an app in it doesn't have
to be filmed as macOS' are. [waypipe](https://gitlab.freedesktop.org/mstoeckl/waypipe)
passes what the app says to its desktop on to this one instead:

- `src/darwin-vsock` is a kernel extension. PureDarwin's kernel has vsock,
  the sockets between a virtual machine and its host, but nothing that
  carries them; this does, over virtio. On this side, `vhost-device-vsock`
  runs as the person, so nobody else's programs reach it.
- `darwin-app-server` (`src/puredarwin-apps`) runs in PureDarwin as the
  account `user`. It lists the apps, and starts one under waypipe when this
  PC asks. The app ends when its windows here do.
- `puredarwin-apps` asks it, from here: `watch` keeps the app grid's entries,
  `puredarwin.<app>.desktop`, and `open` shows one app. The compositor
  treats the windows as [a sandboxed app's](app-machines.md).

PureDarwin starts one file that holds its kernel and every extension the start
needs, so `puredarwin-predeploy` joins that file again with one more, using
PureDarwin's own `kc-builder`. All of it is built from source with LosOS.

While someone is logged in on PureDarwin's own screen, the apps' menus are not
in their windows, because they look for that desktop's menu bar.

### Its graphics

PureDarwin has a driver for QEMU's virtual graphics card, with OpenGL, Vulkan
and Metal that this PC's card runs. If the PC has no card, or its driver can't do
that, PureDarwin starts without it and draws on the processor.

## Apple silicon

dockur/macos runs Intel macOS, so macOS app support is for x86-64 only.
The macOS after it, for Apple silicon, is
[an app of its own](apple-systems.md), without a virtual machine.
On an Apple silicon Mac, arm64 macOS runs in QEMU's vmapple machine, and
[arm64 macOS](macos-arm64.md) describes that machine. The app server and
`app-windows` are the same on both.
