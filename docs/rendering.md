# How the desktop draws

derisk's compositor draws the whole desktop on the processor, with Mesa's
llvmpipe. The graphics card only scans the finished frame out to the screen.
Its 3D engine is left to [the apps](#what-the-apps-draw-with), and to a
virtual machine that is given a card, such as the
[gaming machine](gaming-machine.md).

![The overview, drawn by llvmpipe](images/rendering-overview.png)

Nothing about this is visible. The picture above is the desktop as it comes
out of the compositor with nothing but the processor drawing it.

## What the compositor does so that this is fast

Drawing a frame on the processor costs in proportion to its pixels. A 4K
frame is four times a 1080p one, so the compositor avoids drawing pixels
twice:

- **Nothing is drawn while nothing changes.** A still desktop costs nothing.
- **Only what changed is drawn.** The chrome, the window frames and the
  built-in apps (Files, Settings, ...) are compared with the frame before,
  mesh by mesh, and the box around the ones that differ is drawn again with
  what the clients changed. A highlight under the pointer, a typed letter or
  a blinking caret draw that box and nothing else.
- **Only that is copied to the screen.** The screen has two or three buffers,
  and each remembers how old it is. Each is brought up to date from the
  areas that changed since it was last shown. A moving pointer copies two
  small areas, not the screen.
- **Blur costs less.** Where the processor draws, a frosted-glass panel is
  taken down to a quarter of its size in one pass and brought back up with
  one texture tap per pixel, instead of eight. The picture is the same to the
  eye.

## What the apps draw with

Apps draw with the graphics card, where it has a 3D engine. The compositor
offers them its buffers (dma-bufs) and names the card, so OpenGL and Vulkan
find the card's own driver. When an app has finished a frame, the card copies
the part that changed to memory, and the processor draws it into the desktop.
An app that draws faster than the screen has at most two frames copied for
each one the desktop draws, so it can't slow the other windows down.

Every app does this until you switch it off for that app in **Settings >
Graphics card**, which lists them all. The app then draws on the processor
from its next start. How that is done depends on the app:

| App | Switched off, it |
| --- | --- |
| derisk's own and installed programs | starts with the variables that have OpenGL and Vulkan take Mesa's software drivers |
| Flatpak apps | loses `devices=dri` in Flatpak's own overrides, as with **GPU acceleration** in Settings > Privacy. derisk's own Flatpaks get the variables of the first row too |
| Android | has its whole Pixel [drawn by SwiftShader](android-apps.md#the-gpu) |
| Windows' apps | start without [the driver](windows-graphics.md) from then on |
| macOS | is no different: it [doesn't draw with the card yet](macos-apps.md#graphics); [PureDarwin](macos-apps.md#its-graphics) starts without it |

The switches of the first row work when the desktop starts the app. One that
is started from a terminal, or by another program, draws with the card.

The switches are in derisk's settings file as `graphics.off`, a list of app
IDs. `losos-draws-with-card org.derisk.android` asks it for one, and fails
when that app is to draw on the processor.

A card without a 3D engine, such as a virtual machine's plain display, leaves
the apps shared memory and Mesa's software drivers. A card that a virtual
machine has been given is not the desktop's any more: apps draw with the other.

Flatpak apps draw on the card directly. One in [a container](app-machines.md) passes its
drawing to the card in another way:
[The graphics card](app-machines.md#the-graphics-card).

Where there is no card with a 3D engine, or it was taken from an app, a
Flatpak app of GTK 4 draws with cairo (`GSK_RENDERER=cairo`,
`src/losos-app-machine/src/drawing.rs`), and one that wants OpenGL with Mesa's
softpipe, as llvmpipe [makes machine code](jit.md). By itself GTK would prepare Vulkan and
OpenGL, find that both draw on the processor, and take Vulkan. On 4 processor
cores without a card, GNOME's Calculator then opened in 0.86 s and took 199 MB
of memory. With cairo it opens in 0.32 s and takes 56 MB, and a list scrolls at
the same 62 frames a second for half the processor time. An app that names its
own `GSK_RENDERER`, or a person who does with `flatpak override`, gets that.

## Measured

derisk's session ran nested on a virtual X display with Mesa's llvmpipe on
four threads of a 4-core machine, with two windows (Files and Settings)
open. "Draw" is the median time to draw one frame. These are
[`RUST_LOG=mcsapi_compositor::frames=debug`](https://github.com/losos-project/mcsapi/blob/main/crates/mcsapi-compositor/README.md)
numbers.

| Screen | Typing in the palette, before | after | Overview with the pointer moving, before | after |
| ------ | ----------------------------- | ----- | ----------------------------------------- | ----- |
| 1920 × 1080 | 42 ms | 26 ms | 81 ms | 59 ms |
| 3840 × 2160 | 112 ms | 122 ms | 250 ms | 179 ms |

At 4K the typing figure holds the palette's fade-in, which is a full-screen
change; once it is open, each letter draws a box a few hundred pixels across.
A pointer over the windows and a settled desktop are cheap at every size.
The nested run copies a whole frame to its window on every change, which
the bare seat no longer does, so what the screen copy saves is shown by
telling the nested run to treat its buffers as two frames old: a moving
pointer over the apps then took 0.7 cores of the machine instead of 1.3.

## The desktop never takes the card

No setting moves the desktop to the graphics card. What derisk draws of its own
is all drawn on the processor: the windows' frames, the bar, the overview,
Enhanced Assistance, the dialogs, and the login, lock and setup screens. Those
that are programs of their own start with the variables that name Mesa's
software drivers. Those that the compositor draws load Mesa's lavapipe before
the first of them appears.

If Mesa has no llvmpipe, or the card's display will not take what it draws,
the compositor logs why and draws on the card itself. The log says what drew:
`journalctl -u derisk-display-manager | grep drawing`.
