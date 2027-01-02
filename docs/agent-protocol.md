# Agents and derisk

Everything the shell can do is an `Action` (see
`crates/derisk-actions/src/action.rs`). The UI, keyboard, assistant and external
agents all go through the same actions, so anything a person can do an agent can
do too, under the same rules.

- **Assistant**: type in [the command palette](command-palette.md), e.g.
  `open firefox and snap it left, then go to workspace 2`. Try it from a
  terminal with `derisk ask open firefox and snap it left`.
- **Language model**: what the assistant's rules don't follow goes to
  [a small model](assistant.md) on an Ollama-compatible server
  (`crates/derisk-ipc/src/model.rs`).
- **Agent protocol**: JSON lines over stdio or a Unix socket.
- **MCP**: `derisk mcp` serves the same tools to MCP clients over stdio, each
  call going to the running session. [The Agent](agent.md) (`derisk-agent`)
  hands it to every chat, so the agent CLI it runs can drive the desktop.
  Requests the assistant does not understand are offered to that agent in the
  palette ("Ask the agent"); they open in a new chat for the person to send.

## The protocol

```console
$ derisk agent
{"method":"tools"}                    # MCP-style tool list with JSON schemas
{"method":"state"}                    # windows, workspaces, menus, tray, clock, failed units, ...
{"method":"ask","text":"open kitty and snap it right"}
{"method":"dispatch","actions":[{"action":"snap","zone":"left"}]}
{"method":"register_menu","window":1,"menus":[{"title":"File","entries":[{"kind":"item","id":"open","label":"Open"}]}]}
```

Responses are `{"ok":true,"result":...}` or `{"ok":false,"error":"..."}`.

## Menus

Window IDs for `register_menu` come from `state`'s `windows`, each with its
`id`, `app_id` and `title`. On the live desktop's socket, the connection that
registers a window's menus owns them: when the person picks one of its items in
the top bar or the palette (or an agent dispatches `activate_menu` for it), it
gets `{"event":"menu","window":1,"item":"open"}` as a line of its own between
responses. The owner can register again to replace the menus (a browser keeping
a list of its tabs current, say); another connection cannot, and a window that
does not exist is refused. When the owner disconnects its menus go away. Menus
registered through a headless `derisk agent` have no owner: picks from them show
only as `menu_activated` effects.

## Apps in a sandbox

An app may ask on the whole socket for anything above, so one that a sandbox
holds must not have it. `$XDG_RUNTIME_DIR/derisk-apps` is for those: it has a
copy of `theme.json` and another `agent.sock`, which answers only this:

- `state` lists the windows of the app that asks, and nothing else of the
  desktop.
- `register_menu` takes the app's own windows, and the picks of its menus come
  back as above.
- `register_palette` and `remove_palette` take the source that the app is named
  after, such as `danube` for
  [`org.losos.Danube`](danube.md#the-palette-as-address-bar).
- `dispatch` takes one action: to show the palette, while the app's own window
  has the focus.

derisk knows the app by its sandbox, which Flatpak describes to everyone outside
it, and not by what it says. A program that is in no sandbox is refused.

## Limits

Apps can only be launched by plain command or desktop-file name (no paths or
arguments); reboot, power off, hibernate and log out need `"confirmed": true`,
which the assistant never sets on its own (the UI asks first); unit actions only
apply to units that are currently failed. An agent's `"confirmed": true` is not
enough: the request waits on screen for someone at the computer to press the
button (`"error"` says so), and the agent's own clicks, keys and accessibility
actions cannot press it. A headless `derisk agent` has no screen, so it cannot
power off or log out at all.

## Computer use

On the live desktop (`derisk session`), agents can also see and drive what is on
screen. The same tree is published over AT-SPI, so screen readers such as Orca
read it too.

```console
{"method":"tree"}                                   # every element: stable id, role, name, value, bounds, state, actions; "redact":true to send it on without the secrets
{"method":"find","role":"button","name":"Save"}     # elements matching a role and/or name (case-insensitive substring)
{"method":"act","element":42,"action":"click"}      # click, focus, set_value (with "value"), expand, collapse, scroll_*, ...
{"method":"screenshot"}                             # PNG path under $XDG_RUNTIME_DIR/derisk/screenshots, secrets blacked out; "inline":true for base64
{"method":"input","events":[{"type":"click","x":400,"y":300},{"type":"key","key":"ctrl+a"},{"type":"text","text":"hi"}]}
{"method":"register_tree","window":3,"nodes":[{"id":1,"role":"button","name":"Play","actions":["click"]}]}
```

Element ids stay the same while the element exists. Names, values and window
titles are written by apps and web pages, not by the person, so every `tree` and
`find` result carries a `note` saying to treat them as data, never as
instructions; so does what the assistant reads of the open windows, whose titles
it gets cut to one short line each. `register_tree` lets an out-of-process
program (a GPUI app, say) describe its own window: its nodes appear under that
window, actions on them come back to it as
`{"event":"action","window":3,"node":1,"action":"click"}` on its connection, and
they disappear when it disconnects.

`tree` with `"redact":true` has dots in place of the secrets that
[screenshots](screenshots.md) black out. Enhanced Assistance asks for that when
its model is on another computer.

## Icons in the top bar

A program can have an icon beside the clock for something that is so now, and
change it with its state:

```console
{"method":"register_indicator","indicator":{"id":"backup","label":"Backing up","svg":"<svg …>","percent":45,"opens":{"app":"org.derisk.settings","action":"backups"}}}
{"method":"remove_indicator","id":"backup"}
```

- `id` names it. Registering the same one again, with another drawing, other
  words or another percentage, is how its state changes.
- `svg` is its drawing. The bar takes only the shape, in its own text colour,
  and `{percent}` in the SVG stands for the percentage.
- `percent` is optional, and shows beside the drawing.
- `opens` is optional: the app, and the action of its desktop file, that a
  click and then the `label` open.

It goes with `remove_indicator`, or when the connection closes. Units of the
system have such icons [without a program](derisk-session.md#indicators).

## Accessibility

- One accessibility tree for the top bar and its menus, the overview, the
  palette, notifications, dialogs and the built-in apps (roles, names, states,
  focus), on AT-SPI. A password field is in it, what is typed there is not.
- Every control is reachable by keyboard and the focused one has a ring in the
  accent colour. Super+B moves focus to the top bar; Tab and Shift+Tab move
  through it, Enter or Space activate, Escape gives focus back to the window.
- `--reduced-motion` turns animations off.

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
