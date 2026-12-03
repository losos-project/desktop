# smithay-tauri design

## What it is

A Smithay Wayland compositor whose desktop shell is a Tauri v2 webview.
Plain Tauri is a Wayland client inside somebody else's compositor; here the
same binary is the compositor, and the webview is one privileged client of
it.

## Architecture (chosen: shell as a privileged Wayland client)

```
smithay-tauri (one binary)
├── compositor process  (calloop + smithay 0.7)
│   ├── backends: headless (Pixman, CPU, offscreen) | winit (nested, GLES)
│   ├── protocols: wl_compositor, wl_subcompositor, wl_shm, xdg_wm_base,
│   │   wl_seat, wl_output + xdg_output, wl_data_device_manager
│   ├── public socket  wayland-N           -> ordinary clients (foot, ...)
│   ├── private socketpair, WAYLAND_SOCKET -> the shell, tagged ClientRole::Shell
│   └── IPC server  $XDG_RUNTIME_DIR/smithay-tauri-<wayland-N>.sock (JSON lines)
└── shell process = the same executable re-exec'd as `smithay-tauri shell`
    ├── Tauri v2 + WebKitGTK, GDK_BACKEND=wayland, frontend embedded
    └── tauri plugin "smithay-tauri": IPC client -> invoke commands + events
```

Why not render the webview offscreen inside the compositor (option b):
WebKitGTK has no supported offscreen API on GTK3 (WPE is the offscreen port,
and Tauri does not run on WPE); OffscreenWindow + manual input injection
breaks IME, accessibility, popups and damage tracking, and it would put a
GTK main loop inside the compositor's event loop, so a hung page would hang
the compositor. A separate client process keeps the compositor alive when
the webview crashes (it can respawn it) and needs nothing from WebKit but
plain Wayland. This is the cosmic-comp/niri model (panel and launcher are
clients), with the shell made privileged by how it connects, not by a
protocol any client could bind.

Privilege: the shell's connection is created by the compositor with
`UnixStream::pair()` and inserted with `DisplayHandle::insert_client`; the
other end is inherited by the child as `WAYLAND_SOCKET`. No race, no PID
matching, no special global.

Shell surface placement: the shell's xdg_toplevel is configured fullscreen
at the output size and kept at the bottom of the stack; it is never listed
as a managed window. Managed windows are tiled (master/stack) inside the
work area: the output minus the shell's reserved left strip
(`--reserve-left`, default 280 logical px).

Rendering is on the CPU (AGENTS.md): the headless backend uses Smithay's
PixmanRenderer. The winit backend is for nested development and uses GLES,
which is llvmpipe on a machine without a GPU. A udev/DRM backend with
Pixman + dumb buffers is the remaining backend for real sessions.

The shell is told to avoid GPU paths: WEBKIT_DISABLE_DMABUF_RENDERER=1 and
WEBKIT_DISABLE_COMPOSITING_MODE=1, so WebKitGTK and GTK commit wl_shm
buffers.

## IPC protocol (JSON lines over a Unix stream socket)

Request: `{"id": <u64>, "method": "<name>", "params": {...}}` (params
omitted when empty).

| method      | params                        | ok result            |
|-------------|-------------------------------|----------------------|
| windows     |                               | `Window[]`           |
| outputs     |                               | `Output[]`           |
| focus       | `{"window": <u64>}`           | `null`               |
| close       | `{"window": <u64>}`           | `null`               |
| spawn       | `{"command": ["foot", ...]}`  | `{"pid": <u32>}`     |
| screenshot  | `{"path": "/abs/file.png"}`   | `{"width","height"}` |
| subscribe   |                               | `null`, then events  |
| quit        |                               | `null`               |

Response: `{"id": n, "ok": <result>}` or `{"id": n, "error": "<message>"}`.

Event (only after subscribe): `{"event": "window_opened", "window": Window}`,
`window_changed` (same shape), `window_closed` `{"id"}`,
`focus_changed` `{"id": <u64>|null}`, `shell_mapped` `{}`.

`Window = {id, app_id, title, focused, x, y, width, height}`;
`Output = {name, x, y, width, height, refresh_mhz}`.

## JS side

`ui/` is one Bun workspace, strict TypeScript only: `bindings/` (the typed
client, transport-agnostic, used by the shell over Tauri invoke and by tools
over the socket), `shell/` (React 19 shell UI following the losos-ds
markup/token conventions, bundled by `bun build`), `ctl/`
(`smithay-tauri-ctl`, compiled with `bun build --compile` to a single
executable, talks to the socket with `Bun.connect({unix})`), `tests/` (bun
test).
