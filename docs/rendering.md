# How the desktop draws

derisk's compositor draws the whole desktop on the processor, with Mesa's
llvmpipe. The graphics card only scans the finished frame out to the screen.
Its 3D engine stays idle, so it is free for a virtual machine that is given
the card, such as the [gaming machine](gaming-machine.md).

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

Apps still draw with whatever driver they choose. They reach the compositor
through shared memory: it offers no dma-bufs while the processor draws, because
a frame an app's GPU drew would only have to be read back by the processor.

## Measured

derisk's session ran nested on a virtual X display with Mesa's llvmpipe on
four threads of a 4-core machine, with two windows (Files and Settings)
open. "Draw" is the median time to draw one frame. These are
[`RUST_LOG=mcsapi_compositor::frames=debug`](https://github.com/losos-project/mcsapi/blob/main/crates/mcsapi-compositor/README.md)
numbers.

| Screen | Typing in the palette, before | after | Overview with the pointer moving, before | after |
| ------ | ----------------------------- | ----- | ----------------------------------------- | ----- |
| 540 × 1170 (phone) | 23 ms | 11 ms | 26 ms | 19 ms |
| 1920 × 1080 | 42 ms | 26 ms | 81 ms | 59 ms |
| 3840 × 2160 | 112 ms | 122 ms | 250 ms | 179 ms |

At 4K the typing figure holds the palette's fade-in, which is a full-screen
change; once it is open, each letter draws a box a few hundred pixels across.
A pointer over the windows and a settled desktop are cheap at every size.
The nested run copies a whole frame to its window on every change, which
the bare seat no longer does, so what the screen copy saves is shown by
telling the nested run to treat its buffers as two frames old: a moving
pointer over the apps then took 0.7 cores of the machine instead of 1.3.

## Drawing with the card

Turn **Settings > Power > Draw the desktop with it** on to use the graphics
card for your own session. It takes effect at the next sign-in. The setting
is yours; the login screen has no settings of its own and follows the system's:

```nix
losos.desktop.gpuRendering = true;
```

sets it for everyone, the login screen included. `MCSAPI_RENDERER=gpu` in
the compositor's environment does the same for one run.

If Mesa has no llvmpipe, or the card's display will not take what it draws,
the compositor logs why and draws on the card itself. The log says what drew:
`journalctl -u derisk-display-manager | grep drawing`.
