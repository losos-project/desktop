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

The app grid's **macOS** is a derisk core app, `org.derisk.macos`, laid out
as [Android's](android-apps.md) is. **Set up** there starts the person's own
`macos-app-support-setup` unit through `macos-app-support`. On a computer
that is not a Mac, a card says what Apple's licence allows and waits for
**Use PureDarwin**, **Set up macOS anyway** or **Cancel**. Closing the card
cancels. The answer is kept in `~/.local/state/macos-app-support`, so it asks
once. **Choose another system**, on the app's Home page while nothing runs,
asks again. Without KVM the card offers PureDarwin only.

For macOS, the unit then goes on:

1. It checks that the computer has KVM. In a virtual machine, that needs
   nested virtualisation turned on in the host.
2. It makes a token that the app server in macOS and `app-windows` here
   share, in `~/.config/app-windows/macos/token`.
3. It writes a container of the person's own, with
   [dockur/macos](https://github.com/dockur/macos) 3.12, and starts it
   with rootless Podman and podman-compose. Its disk is in
   `~/.local/share/macos-app-support`. It gets half the computer's memory
   (4 to 16 GB) and half its processors (2 to 8).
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

The app's Home page shows how far this is, with a percentage while something
downloads, and **Show screen** opens macOS's screen again
([how it knows](windows-apps.md#its-progress)).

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

## Every time after

`macos-app-support` starts the container if it has stopped, waits for the
server, and runs `app-windows show`. Each macOS app's entry runs
`macos-app-support open ID`, which does the same and then starts the app.
A `.dmg` or `.pkg` downloaded here or opened in Files opens in macOS
([Mac packages](app-windows.md#mac-packages)).

## A new server

`app-windows` talks only to a server of its own protocol version. When the
image brings another server, opening a macOS app or pressing Start fills the shared folder
again and a notification asks for the same command in macOS's Terminal as the
first time, which builds and starts the new one:

```sh
sudo mount_9p shared && /Volumes/shared/install
```

## Graphics

Where the computer has a GPU render node, the container gets `/dev/dri` and
dockur's `GPU=Y`. macOS then draws with
[Reims vGPU](https://github.com/steelbrain/reims-vgpu): macOS's own
`AppleParavirtGPU` driver sends Metal, which the host runs on its GPU
through Vulkan. Without a render node, or with macOS switched off in
**Settings > Graphics card**, QEMU's VMware adapter draws in software. The
switch stands for all of macOS. Podman cannot change the devices of a
container that is made, so a stopped one is made again before it next starts
(`nixos/pkgs/macos-app-support-card.nix`), with macOS's disk kept. Either way, the app server captures each window with
ScreenCaptureKit and encodes it with VideoToolbox, and `app-windows`
decodes it here through VA-API where it can.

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

`puredarwin show` starts the person's own `puredarwin.service` and opens its
screen in one window:

1. The first time, it downloads PureDarwin's desktop image from its GitHub
   release, about 660 MB, and checks it against the checksum in
   `nixos/pkgs/puredarwin.nix`. It makes `~/.local/share/puredarwin/disk.img`
   from it, grown from 6 GB to 64 GB. The file takes up only what is used.
2. QEMU runs it with half the computer's memory (2 to 8 GB) and half its
   processors (2 to 8), under KVM where there is one. Without KVM it is
   emulated and slow.
3. PureDarwin asks for a password for its account, `user`, on its own login
   screen.

The macOS app's Home page shows how much of the download is there and
whether PureDarwin is starting, running or off, with Start, Stop and Show
screen for it.

Closing the window leaves PureDarwin running. Shut it down from its own
menu, with `puredarwin stop`, or by logging out. It reaches the network
through [passt](https://passt.top/), and nothing reaches it. It does not reach
the services this PC keeps to itself on 127.0.0.1, such as the assistant's
model; only its DNS questions go to the PC's own resolver. A service that
listens on all of the PC's addresses is still open to it, as to any program
here, because the firewall only stops other computers.

Mac apps go in the way they do on a Mac: download one in PureDarwin's
browser, open the `.dmg` or `.pkg`, and drag it to Applications. Its apps do
not get windows of their own here, because `macos-app-server` needs
ScreenCaptureKit, and PureDarwin's answers that screen capture is not
available. Its screen is drawn in software.

## Apple silicon

dockur/macos runs Intel macOS, so macOS app support is for x86-64 only.
On an Apple silicon Mac, arm64 macOS runs in QEMU's vmapple machine, and
[arm64 macOS](macos-arm64.md) describes that machine. The app server and
`app-windows` are the same on both.
