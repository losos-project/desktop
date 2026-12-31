# Themes and wallpaper

## Themes

Everything derisk draws, and every app it can reach, follows one theme from
mcsapi's theming engine (`mcsapi-theme`). Settings → Appearance picks it:
**Automatic** is the built-in dark or light theme with your accent, kept at 3:1
contrast; any other entry is a theme file, `<id>.theme` under `derisk/themes` in
`$XDG_DATA_HOME` or `$XDG_DATA_DIRS`, which can inherit from another and change
only what it needs:

```toml
name = "Paper"
inherits = "derisk-light"

[colors]
accent = "rose"

[icons]
theme = "Papirus"
```

The session publishes the active theme under `$XDG_RUNTIME_DIR/derisk` whenever
settings change, each file replaced atomically: `theme.json` (colors, tokens,
fonts, icons and the freedesktop appearance values) for any consumer,
`android/values/colors.xml` for the Android translation layer, and GTK
`settings.ini` files. Apps launched from the shell get `XDG_CONFIG_DIRS` with
those GTK settings first (your own `~/.config/gtk-*` still wins) and
`XCURSOR_THEME`/`XCURSOR_SIZE`. The cursor theme also goes to GSettings
(`cursor-theme`), which GTK prefers to `settings.ini`, and to the user manager's
environment, as the icon theme does. `x2mcsapi --theme <id>` restyles web,
Electron, GTK and Qt apps from the same theme.

## Wallpaper

Settings → Wallpaper picks derisk's gradient, one color, a two-color gradient, a
PNG/JPEG/WebP picture (fill, fit, stretch, center or tile), a slideshow of a
folder's pictures (every 1 to 1440 minutes, in order or shuffled), a looping
video, or a web page. Videos play silently through an `ffmpeg` child process
(`$DERISK_FFMPEG`, else `ffmpeg` on `PATH`) at 30 fps, at most 1080p, and pause
while a window fills the screen and in low power mode. A web page (an
`http(s)://` address, or a local HTML file) is drawn by Danube, the LosOS
browser (`$DERISK_DANUBE`, else `danube` on `PATH`), started as
`danube --background URL --size WxH --scale S`: it sends each frame down a pipe
as ffmpeg does, at most 1440p, makes no sound, takes no input, and pauses when
the video would (derisk writes `hide` and `show` on its stdin). Anything that
fails to load falls back to the gradient and is logged. The page previews the
choice and shows thumbnails of what it finds in Pictures, Videos and the system
backgrounds.
