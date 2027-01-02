# How the desktop draws

derisk's compositor draws the desktop on the processor and on the graphics
card. It shares the work as evenly, by the time each takes, as what can move
between them allows.

![The overview](images/rendering-overview.png)

## Who draws what

| What | Drawn by |
| --- | --- |
| The apps' windows, which the card has already | the card |
| Frosted glass, which is the same small sum for very many pixels | the card |
| The copy of the finished frame to the screen | the card |
| Text and widgets: the bar, the overview, dialogs, login, lock and setup screens | the processor, with Mesa's lavapipe |
| The wallpaper, the windows' frames and the rest of the desktop's own layers | the one that was busy for less time lately |

The last row keeps the two even. The card says by its own clock how long it
took for each frame, and the compositor measures how long the processor took.
Before a frame is drawn, the layers that both can draw are given out, the
smallest first, to the processor until it would be busy for as long as the
card. It draws them with Mesa's llvmpipe, and the card shows them as pictures.
The picture is the same whoever drew it.

The processor never gets more than half of the time between two frames, so a
slow one makes no frame late. Then the card draws more.

Text and widgets stay with the processor even when it is the busier one, because
GPUI, which draws them, has one device for the whole process. Beside a fast card
the processor therefore works for longer than half of the time, and every layer
that can move is on the card.

**A computer whose card has no 3D engine**, such as a virtual machine's plain
display, or whose card was given to a virtual machine, draws the whole desktop on
the processor with llvmpipe. So does one whose driver fails when the desktop
starts.

A card that stops and is reset by its driver can end the session, as it ends
the app that it drew for. derisk's display manager sees that the desktop
crashed. From then until the computer starts again, the processor alone draws
the login screen and every session, so a faulty driver does not end the next
one too. First-boot setup and the installer are always drawn by the processor.

The log says what draws, and once an hour how long each of the two took:

```bash
journalctl -b -t derisk | grep -E "GL Renderer|who drew"
```

## What the compositor does so that this is fast

Drawing a frame costs in proportion to its pixels, most of all on the
processor. A 4K frame is four times a 1080p one, so the compositor avoids
drawing pixels twice:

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
- **Blur costs less without a card.** Where the processor draws all of it, a
  frosted-glass panel is taken down to a quarter of its size in one pass and
  brought back up with one texture tap per pixel, instead of eight. The
  picture is the same to the eye.

## What the apps draw with

Apps draw with the graphics card, where it has a 3D engine. The compositor
offers them its buffers (dma-bufs) and names the card, so OpenGL and Vulkan
find the card's own driver, and the card puts a finished frame on the screen
without a copy. That is so for every app: derisk's own, installed programs,
Flatpak apps, and the ones of [Android](android-apps.md#the-gpu),
[Windows](windows-graphics.md), [Linux systems](linux-apps.md) and
[PureDarwin](macos-apps.md#its-graphics). There is no switch for it. Apps that
were switched off in the Settings of an earlier version get the card back at the
next login.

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

These numbers are of the processor drawing everything. derisk's session ran
nested on a virtual X display with Mesa's llvmpipe on four threads of a 4-core
machine, with two windows (Files and Settings) open. "Draw" is the median time
to draw one frame. These are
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
