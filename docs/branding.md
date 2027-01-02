# Branding

Four options say whose OS this is: its name, its logo, its accent color and its
wallpaper. Changing them changes no source file and builds no program again.

```nix
losos.branding = {
  name = "Example OS";
  logo = ./logo.png;
  accent = "#e8590c";
  wallpaper = ./wallpaper.jpg;
};
```

| Option | Where it shows | Without it |
| --- | --- | --- |
| `name` | The boot screens, the installer, the tour's welcome, derisk's search field, the sender of derisk's notifications, `/etc/os-release` | LosOS Desktop |
| `logo` | The boot screens, and the lower right corner of the login screen and of the default wallpaper. Someone who picks another wallpaper no longer sees it on their desktop or lock screen | LosOS Desktop's logo |
| `accent` | The login screen, the line on the boot screen, and the desktop of everyone who picked no accent | derisk's teal |
| `wallpaper` | The login screen, and the desktop of everyone who picked no wallpaper | derisk's gradient with the logo on it |

The logo is a PNG on a transparent ground, at best 1024 pixels square. It shows
on dark and on light grounds. The salmon swims only in LosOS Desktop's own logo;
any other stands still while the computer starts. The wallpaper is a PNG, JPEG
or WebP picture. The installer takes the same four, and calls itself
"Example OS installer".

What a person picks in Settings wins. **System** among the accents and
**Default** among the wallpapers go back to the brand's, and follow it when an
update changes it.

## How derisk reads it

derisk has no brand built in. Each of its programs reads the system's
[`os-release`](https://www.freedesktop.org/software/systemd/man/latest/os-release.html)
when it starts, so this works on any distribution:

| Field | What it holds |
| --- | --- |
| `NAME` | The name |
| `LOGO` | The logo, as the name of an icon in an icon theme, or as a path |
| `DERISK_ACCENT` | The accent, as `#rrggbb` |
| `DERISK_WALLPAPER` | The path of the wallpaper |

A field that is missing leaves derisk's own: its name, its "d", its teal and its
gradient. In a Flatpak, derisk reads the computer's file,
`/run/host/os-release`, and finds the icon in `/run/host/share/icons`, so its
Flatpaks show the same brand.

`nixos/modules/branding.nix` writes the fields and puts the logo into the
hicolor icon theme as `losos-desktop`.

To try a brand without changing the system, name another file:

```console
$ cat example-os
NAME="Example OS"
LOGO=/home/ada/logo.png
DERISK_ACCENT="#e8590c"
DERISK_WALLPAPER=/home/ada/wallpaper.jpg
$ DERISK_OS_RELEASE=$PWD/example-os derisk session
```
