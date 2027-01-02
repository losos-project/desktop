# Themes and wallpaper

## Themes

![The Appearance page of Settings in the light style: theme, style, accent colour, text size, motion, blur and opacity](images/themes-light.png)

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
fonts, icons, the freedesktop appearance values, and whether sizes are `compact` or
`roomy`) for any consumer (an app in a sandbox reads a copy under
`$XDG_RUNTIME_DIR/derisk-apps`),
`android/values/colors.xml` for the Android translation layer, and GTK
`settings.ini` files. Apps launched from the shell get `XDG_CONFIG_DIRS` with
those GTK settings first (your own `~/.config/gtk-*` still wins) and
`XCURSOR_THEME`/`XCURSOR_SIZE`. The cursor theme also goes to GSettings
(`cursor-theme`), which GTK prefers to `settings.ini`, and to the user manager's
environment, as the icon theme does.

The entries of a sidebar are symbolic icons in the color of the text. An icon
that the set theme lacks comes from Papirus, and where that is not installed,
from any other theme that has a symbolic one. Only the logos of other systems
are pictures, drawn without their colors.

## Sizes

Everything is compact on a computer without a touchscreen, and has room for a
finger on one with a touchscreen: the top bar, its menus, search, dialogs, the
login and lock screens, the setup, the installer, every derisk app, Danube, and the
GTK and Qt themes below. There is no setting for it. derisk asks the kernel, in
`/sys/class/input`, whether a touchscreen is connected, and looks again every
second, so plugging one in or out changes the sizes at once. A touchpad, a mouse
and a tablet that only a pen writes on are no touchscreens.

| | Without a touchscreen | With one |
| --- | --- | --- |
| Button, field | 28 px high | 36 px |
| Text | 13 px | 14 px |
| Space between things | 8 px | 12 px |
| Top bar | 24 px | 28 px, or 32 px on a screen under 1600 px wide or 900 px high |

derisk's own code writes the size for a touchscreen, through `Measure::space`,
`Measure::text` and `Measure::control` of `mcsapi-components-gpui`, which make it
smaller. Lines, corners and icons are plain `px`.

## Apps of other toolkits

derisk makes a theme for GTK and one for Qt from the active theme, with its
colors, accent, corners and fonts, and makes them again when it changes. mcsapi's
`x2mcsapi` crate has the code. The files go to your home, where apps look for
them in a Flatpak's sandbox too:

| File | Read by |
| --- | --- |
| `~/.themes/derisk-<hash>/` | GTK 3, GTK 4, and Kvantum for Qt |
| `~/.config/Kvantum/kvantum.kvconfig` | Kvantum, for the theme's name |
| `~/.config/gtk-4.0/gtk.css` | libadwaita, which takes no theme |

If you have a file of your own at one of the last two, derisk leaves it alone,
and those apps look as your file says. The hash is another one for another look.

- **GTK 3 and 4.** The theme is adw-gtk3 with derisk's changes. derisk writes its
  name to GSettings (`gtk-theme`), with light or dark (`color-scheme`) and the
  fonts. GTK 3 reads them there, GTK 4 through the settings portal. Running apps
  change at once.
- **libadwaita**, which most GNOME apps use, gets the colors, for light and for
  dark. A running app changes between those two, and shows another accent once you
  start it again.
- **Qt 5 and 6.** Kvantum draws them, because derisk sets `QT_STYLE_OVERRIDE` for
  every app it launches and for the user manager and D-Bus activation. If the
  session starts with another style in that variable, that one stays. A running
  app keeps its theme until you start it again. The image has Kvantum for Qt 6,
  as nothing in it uses Qt 5.
- **Flatpak apps** may [read the three places](flatpak-sandbox.md#permissions),
  and no more of your settings. Kvantum is in LosOS's
  [KDE runtimes](flatpak-remote.md), for Qt 6 and Qt 5. A Qt app on another
  runtime, with its own Qt, keeps Qt's look.

Some things stay as the app has them: the size of the font in Qt apps, a page or
editor that an app paints in its own colors, the color schemes of KDE's apps, and
all of an app in a machine of its own, which has that system's look.
`x2mcsapi --theme <id>` makes the same themes by hand, and style sheets for web
and Electron apps.

## Wallpaper

Settings → Wallpaper picks the default ([the system's picture](branding.md), or
derisk's gradient with the system's logo), one color, a two-color gradient, a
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

![The Wallpaper page of Settings: a preview, the background and the lock screen's picture](images/wallpaper-settings.png)

The logo belongs to the default. With any other wallpaper it is gone from the
desktop and from the [lock screen](derisk-lock-and-login.md), also while the
gradient shows there, and it comes back with the default.

### Wallpapers from Wallhaven

With **Picture** chosen, the page also searches
[Wallhaven](https://wallhaven.cc) through its free API. Type what to look for
and press Enter, or search for nothing to see last month's favourites. **Best**,
**Newest** and **Random** say which come first. Every picture is at least as
large as your screen and lies or stands as it does, and only pictures rated safe
for work are asked for and shown. A click downloads one to `Pictures/Wallpapers`
and chooses it, and Save makes it the background. **Show on Wallhaven** opens its
page, which says who made it: the pictures belong to their authors, and LosOS
comes with none of them.

Wallhaven is asked only when you search. It gets the words, the order and the
size of the screen, with no account or key, and sees your address as any website
does. In [schizo mode](schizo-mode.md) the search goes through Tor like all else,
and Wallhaven may refuse an address of Tor's. The page says so then.

The pictures come from strangers, so Settings does not decode them itself. It
starts one process for each (`derisk-gpui decode`), which gets the file's bytes,
gives up every system call that reaches files, the network or other programs, and
answers with plain pixels. The wallpaper is written anew from those pixels, so the
session and the lock screen never read the downloaded file.
