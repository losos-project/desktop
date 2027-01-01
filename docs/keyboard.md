# Keyboard layouts and special keys

## Layouts

**Settings › Keyboard & pointer** lists the layouts your keyboard types. Type
in the field under them to find more; there is room for four, which is as many
as a keymap holds. A change asks for an administrator's password, and the
desktop follows it within a second. The layout at the top is the one each
session starts in.

With more than one layout, Caps Lock goes on to the next one and a display near
the bottom of the screen names it. Shift+Caps Lock turns capitals on and off.
With one layout, Caps Lock is Caps Lock.

![Settings' Keyboard & pointer page lists Slovak (QWERTY) and English (US), each with a Remove button, over a field to add one; near the bottom of the screen the display says English (US)](images/keyboard-layouts.png)

The login and lock screens name the layout under the password field, so you see
which one a password is typed in, and Caps Lock switches it there too.

First-boot setup saves a second layout beside the one you pick: English (US), or
your language's own where the one you picked has Latin letters and the
language does not. Somebody who picks an English layout gets that one alone.

### How it works

The layouts are systemd-localed's (`localectl status`), in
`/etc/X11/xorg.conf.d/00-keyboard.conf`. derisk adds XKB's option
`grp:caps_toggle` when there are several, unless an option that starts with
`grp:` is saved already, so another key stays yours to choose:

```bash
localectl set-x11-keymap sk,us "" qwerty, grp:alt_shift_toggle
```

localed waits five minutes for the password, not systemd's usual 25 seconds
(`SYSTEMD_BUS_TIMEOUT` in `nixos/modules/setup.nix`).

The compositor switches, before any window sees the key. Windows get the new
layout but never the key itself, which a guest would take for its own Caps Lock.

Apps of Windows, macOS, Android, Ubuntu and Fedora type in the layout too, as
they are sent the characters and not only the keys' places. The simulated iPhone,
iPad, Apple Watch and Apple Silicon Mac ([Apple systems](apple-systems.md)) see a
USB keyboard instead, so they type in the layout set inside them.

## The F-row and media keys

The session takes these keys itself, over any window, and shows what they
changed in the same display. While the screen is locked they do nothing.

| Key | What it does |
|---|---|
| Volume down, up, mute | The default output, 5% a press |
| Microphone mute | The default input |
| Screen brightness down, up | The panel, 5% a press |
| Keyboard light down, up, on/off | The keyboard's own light |
| Touchpad on, off | The touchpad |
| Play, pause, stop, next, previous | The first player on the session bus, without a display |
| Print | A screenshot |

Nothing answers the keys for switching displays, for the calculator, mail, home
page, search and file manager, or for ejecting a disc. The kernel switches the
radios on its own when the airplane mode key is pressed, and nothing shows it.
