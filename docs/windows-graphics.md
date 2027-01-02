# Windows apps on the graphics card

Windows apps draw with the PC's graphics card through a driver of this
repository. Windows runs in a virtual machine
([Windows app support](windows-apps.md)), which is never given the card itself:
the driver sends each app's Vulkan commands to the PC, and a program of
yours there has the card run them.

Nothing about it is asked. Windows' setup installs it with the app server,
without a window. **Settings > Graphics card** switches it off for Windows, as
it does for every other app.

## The way of a frame

| Where | What | Its source |
| --- | --- | --- |
| In the app | DXVK and vkd3d-proton make Direct3D 8 to 12 into Vulkan, and Mesa's zink does so with OpenGL | nixpkgs, `nixos/pkgs/windows-card/` |
| In the app | `vulkan_losos.dll`, Mesa's Venus, writes Vulkan's commands as bytes | Mesa, `nixos/patches/mesa-windows-card.patch` and `src/windows-card/vulkan` |
| In Windows | `windows-card-server.exe` passes them on to a serial port of the virtual machine | `src/windows-card/server` |
| On the PC | `losos-windows-card` reads them from QEMU's end of that port and gives them to virglrenderer, which calls the card's own Vulkan driver | `src/windows-card/host` |

Buffers and textures do not go through the port. An app and the card read and
write the same memory, which is Windows' own.

There is no kernel driver. Windows 11 loads only those that Microsoft has
signed, so what runs in Windows is ordinary programs and libraries, and Secure
Boot stays on. The serial port's own driver is Red Hat's, which Microsoft has
signed and dockur installs.

## Shared memory

The card can only use memory that stays where it is, and the PC must know where
that is:

1. An app asks `windows-card-server` for memory. The server makes a section of
   large pages, 2 MiB each, which Windows never moves and never writes to its
   disk. Only an account with the right to lock pages can make one, so the
   server runs as SYSTEM.
2. The server writes 16 random bytes at the start of each page and sends them
   to the PC.
3. Windows' whole memory is one file on the PC (a memfd that QEMU makes).
   `losos-windows-card` finds the 16 bytes in it, and with them the page.
4. The server clears the bytes and hands the section to the app. The kernel's
   `udmabuf` makes the same pages into a buffer that the card's driver takes.

Memory goes back to Windows once neither virglrenderer nor the card has it.

`windows-card-server` gives each app only the memory it asked for, and takes
back what an app leaves when it ends. An app that sends something wrong loses
the card, and the others keep it.

## Which apps use it

The app server starts an app through `windows-card-server.exe open`. That tries
Direct3D once. If the card answers, the app is started so that it looks for its
libraries in `C:\Windows\System32\losos-card` before `C:\Windows\System32`,
and so does every program that it starts. 32-bit programs get
theirs from `C:\Windows\SysWOW64\losos-card`. If the card does not answer in 40
seconds, or its driver crashes, the app starts as it always did and Windows
draws it on the processor. A process of its own tries the card, so a crash
there does not keep the app from starting.

Once a program has loaded one of these libraries, it keeps it until it ends,
also when it lets go of it (`src/windows-card/libraries/stay.c`). Windows would
unload it otherwise, and the program would crash when one of its threads ends
and frees what the library had kept for that thread.

Vulkan has no such folder. Every Vulkan program in Windows finds the driver in
the registry.

These still draw on the processor:

- apps from the Store, which Windows starts itself and which take no libraries
  from elsewhere;
- Microsoft Edge, and other browsers and apps made with Chromium or WebView2:
  they load Direct3D from `C:\Windows\System32` alone;
- a program that Windows starts as administrator after a question;
- everything on [Windows' own screen](windows-apps.md#its-screen) that the app
  server did not start.

## On the PC

`nixos/modules/windows-card.nix` has the user unit `losos-windows-card`, which
waits for Windows and ends with it. For every app that asks for the card it runs
`losos-draws-with-card org.derisk.windows`, so the switch in Settings works
from an app's next start and Windows is not restarted.

The unit does nothing on a PC without a card that
[Flatpak apps' machines](app-machines.md#the-graphics-card) could use. NVIDIA's
own driver is one of those it takes, and no NVIDIA card has tried it yet. If
the card refuses Windows' memory, the app draws on the processor.

`nixos/pkgs/windows-app-support-card.nix` gives Windows' container two mounts:
the folder with the port, and a `qemu-system-x86_64` that starts the container's
own QEMU with the shared memory and the port added. A container from an earlier
version is made again with them the next time it is started after having been
stopped, with Windows' disk kept.

What Windows needs is in the `oem` folder, so a Windows that is there already
takes it with [the next new server](windows-apps.md#a-new-server).

## If an app attacks it

An app in Windows that finds a hole in virglrenderer or in the card's driver
runs its code on the PC, as you. These limits are there for that:

- virglrenderer is built with Venus only, and each app's commands run in a
  process of their own;
- before Windows' first command, `losos-windows-card` closes your files to
  itself and to those processes with Landlock. What is left is the Nix store,
  the kernel's `/proc` and `/sys`, `/etc`, derisk's settings, the card, and the
  driver's cache;
- the unit has no network, and seccomp refuses the system calls that programs
  like it do not use.

They cannot use a user namespace, as `ProtectHome=` would, because QEMU's
memory can only be opened from outside its own.

## Trying it without a card

`VK_DRIVER_FILES` with the path of another driver's file makes
`losos-windows-card` take that one. With Mesa's lavapipe it needs no card, but
it does need `/dev/udmabuf`:

```sh
VK_DRIVER_FILES=/path/to/lvp_icd.x86_64.json \
  losos-windows-card ~/.local/state/windows-app-support/card/port
```

OpenGL programs in Windows then need `GALLIUM_DRIVER=zink` and
`LIBGL_ALWAYS_SOFTWARE=1`, as zink takes no processor for a card otherwise.

## Testing

`tools/windows-card-test/run OUT` puts six small programs into the Start menu
of the Windows that is set up here: Direct3D 11, Direct3D 12 and OpenGL, each
for 64-bit and 32-bit Windows. It starts them as a person starts an app, reads
in each window's title what draws it, and leaves the windows' pictures in `OUT`.
The `windows-install` workflow runs it in a fresh Windows 11 every week, with
lavapipe in place of a card (`tools/windows-card-test/prepare`).

`src/windows-card/server/tests/start.ps1`, which the `app-windows` workflow runs
on GitHub's Windows, checks that an app looks for its libraries in the right
folder.
