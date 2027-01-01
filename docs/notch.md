# A laptop's notch

derisk's top bar puts the menus in the middle
([menus](derisk-session.md#menus)). On a display with a notch, they have to go
on both sides of it. Displays do not report a notch, so LosOS Desktop looks up
the laptop's model once: `losos-notch` (`src/losos-notch`) searches for
pictures of it and measures them. `nixos/modules/notch.nix` runs it.

## How it finds out

1. hostnamed says what the computer is (`hostnamectl`). A desktop computer, a
   tablet or a virtual machine is not looked up, nor is a laptop whose firmware
   names no model.
2. [SearXNG](https://docs.searxng.org) runs on this computer while the search
   does, and asks Bing's and Brave's picture search for the maker, the model and
   the word "front". It listens on a socket in the unit's own folder, which no
   other program can open.
3. The preview pictures whose titles have the whole model name are fetched and
   measured: where the display is lit, and whether a dark piece of its top edge
   is missing in the middle.
4. Four pictures have to show a notch of about the same width. One or two can
   be of another laptop.

The answer is in `/var/lib/losos-notch/width`, in thousandths of the display's
width, and 0 stands for no notch. The same laptop is not looked up again. After
a failure, such as no network, the timer tries again the next day.

`journalctl -u losos-notch` says what it saw:

```
Apple MacBook Air M2: 12 of 80 pictures show a notch, so it has one, 115 thousandths of the display wide.
```

## What leaves the computer

The two search engines learn the laptop's maker and model and the computer's
address. The previews come from the engines as well, so no other website learns
anything. In [schizo mode](schizo-mode.md) nothing is searched for.

The pictures come from the network, so the unit that decodes them runs as a
user of its own, sees no home folder and no devices, and can write only its own
folder.

## When it is wrong

It can miss a notch when most pictures have a dark wallpaper. Of nine models
tried, it was right about eight and missed the notch of the 16-inch MacBook Pro
with an M3. Turn off Automatic under Settings, Top bar, Notch and set the width
there (`top_bar.notch`). A width set by hand is used in place of the one found.

derisk uses the one found only while no other display is connected, because it
does not know which display a top bar is on.

## Turning it off

```nix
{
  losos.notch.lookup = false;
}
```

The menus then stay in the middle until a width is set by hand.
