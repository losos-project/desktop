# macOS app support

macOS app support puts a Mac's apps on this desktop. Each macOS app gets
an entry in the app grid and the palette, and each of its windows opens as
a window of its own here, beside the desktop's own. It does for macOS what
[Windows app support](windows-apps.md) does for Windows.

> [!IMPORTANT]
> Apple's licence lets macOS run only on Apple hardware, in a virtual
> machine or not. On a computer whose firmware does not say Apple made it,
> macOS app support says so and asks before it does anything. Going on there
> breaks Apple's licence, and that is the person's own decision. Nothing of
> macOS is in the image: it downloads from Apple the first time.

## What happens the first time

Opening **macOS app support** from the app grid runs
`macos-app-support`, which starts the person's own
`macos-app-support-setup` unit:

1. It checks that the computer has KVM. In a virtual machine, that needs
   nested virtualisation turned on in the host.
2. On a computer that is not a Mac, a card says what Apple's licence allows
   and waits for **Set up anyway** or **Cancel**. Closing the card cancels.
   Going on is remembered in `~/.local/state/macos-app-support`, so it asks
   once.
3. It makes a token that the app server in macOS and `app-windows` here
   share, in `~/.config/app-windows/macos/token`.
4. It writes a container of the person's own, with
   [dockur/macos](https://github.com/dockur/macos) 3.12, and starts it
   with rootless Podman and podman-compose. Its disk is in
   `~/.local/share/macos-app-support`. It gets half the computer's memory
   (4 to 16 GB) and half its processors (2 to 8).
5. dockur downloads macOS 15's recovery from Apple's servers and installs
   it. That takes most of an hour.
6. macOS's own screen opens in the browser, for its Setup Assistant.

When the Setup Assistant is done, one command in macOS's Terminal
installs the app server:

```sh
sudo mount_9p shared && /Volumes/shared/install
```

The shared folder holds the installer, the token and the source of
`macos-app-server` from this image. The installer installs Apple's command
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
image brings another server, opening macOS app support fills the shared folder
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
through Vulkan. Without a render node, QEMU's VMware adapter draws in
software. Either way, the app server captures each window with
ScreenCaptureKit and encodes it with VideoToolbox, and `app-windows`
decodes it here through VA-API where it can.

## Networking

The container uses QEMU's user network. Only the server's port, 7180, goes
into macOS, and it is bound here on 127.0.0.1, so nothing else on the
network reaches the server. The token keeps out anything else on this
computer. The web viewer, on port 8006 inside the container, goes to a free
port on 127.0.0.1.

## Apple silicon

dockur/macos runs Intel macOS, so macOS app support is for x86-64 only.
On an Apple silicon Mac, arm64 macOS runs in QEMU's vmapple machine, and
[arm64 macOS](macos-arm64.md) describes that machine. The app server and
`app-windows` are the same on both.
