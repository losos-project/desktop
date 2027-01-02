# Palette and overview plugins

Every palette row and every overview card comes from a plugin: a WebAssembly
component built against `crates/derisk-plugin/wit/palette/palette.wit` or
`crates/derisk-plugin/wit/widget/widget.wit`. The palette core only ranks,
remembers and draws rows; the overview only lays out and draws cards.

A palette plugin answers `entries` (its catalog, asked again only when the part
of the desktop it reads changes) and `query` (rows for the typed text, such as
the assistant's). A widget plugin answers `render` with cards made of semantic
parts: text in a tone (normal, dim, accent, danger) and an emphasis (normal,
strong, display), progress bars, rows of buttons and apps, grids and text
fields. It never chooses a color, a font or a size in pixels, so the theme draws
every card, and restyling derisk restyles every widget. The clock, calendar,
battery, suggested apps, failed services and notes are widget plugins.

![The overview, with the cards of widget plugins on the right: the clock, suggested apps, services, the calendar and notes](images/overview.png)

The bundled plugins are in `plugins/palette/` and `plugins/widgets/`, one crate
each, built by `derisk-plugin`'s build script
(`rustup target add wasm32-unknown-unknown`).

Both kinds run confined: in derisk's process, with no WASI, only a one-way log
(and, for the palette, the built-in assistant) to call, a fuel budget per call,
capped memory, and a fresh instance every time. A plugin's manifest names the
parts of the desktop it may see (one that does not ask for files never sees a
file name, and one that does not ask for contents never sees what the file index
found in them) and the action kinds its rows or buttons may run, and, for the
palette, the categories of its rows; anything outside it is dropped. Rows that
log out, reboot or power off always need the second Enter.

Besides the bundled ones, derisk loads plugins from
`derisk/palette-plugins/*.wasm` and `derisk/widget-plugins/*.wasm` under
`$XDG_DATA_DIRS` when root owns them and nobody else can write them, and from
the same folders under `$XDG_DATA_HOME` when each carries a detached `.sig`
(`derisk-sign plugin.wasm` makes it, and trusts your key the first time) from a
key in `$XDG_CONFIG_HOME/derisk/trusted/`. A plugin cannot take a name already
loaded for its kind. The palette's interface is `derisk:palette@0.3.0` since
notifications became a category; a plugin built against an older one no longer
loads and has to be built again.

## Feeding a plugin from a program

Programs feed palette plugins over the agent protocol with
`{"method":"register_palette","source":"danube","data":{...}}`; the connection
owns the data and hears of picks from the rows made of it as
`{"event":"palette","source":"danube","command":{...}}` (see
`plugins/palette/browser`). Cards a program registers with `register_widget` are
drawn by the bundled `programs` widget plugin.

The session registers its virtual machines the same way, as the `machines`
source and widget
([Machines in the palette](derisk-windows.md#machines-in-the-palette)), and the
notifications as the `notifications` source while the palette is open. No
connection can take these over.

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
