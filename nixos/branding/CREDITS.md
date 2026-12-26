# Where the logo, the boot screen and the sound come from

## The logo

The 🖥️ emoji with a salmon in front of the monitor, put together at build
time by `logo.nix`. `docs/images/logo.png` is a copy for the README and the
documentation; `nix build .#logo` draws it again.

## monitor.svg

The 🖥️ emoji (U+1F5A5, desktop computer) of
[Noto Emoji](https://github.com/googlefonts/noto-emoji) by Google, under the
Apache License 2.0 (`LICENSES/Apache-2.0.txt`), as the
[Iconify](https://icon-sets.iconify.design/noto/desktop-computer/) set
`noto` 1.2.10 carries it. The drawing is unchanged; `logo.nix` adds the
salmon and its shadow.

## The salmon

The logo of LosOS, and the fish in LosOS Desktop's. It is a live coho salmon
cut out of a NOAA Fisheries photo (Photo: NOAA Fisheries; its use does not
mean that NOAA endorses LosOS), and is kept with its credit in
[losos-project/common](https://github.com/losos-project/common), under
`modules/branding/art/`. Every boot picture is drawn from it there, at
build time.

## splash.script

The desktop's own Plymouth drawing code. common builds it into the
`losos` theme (`nixos/modules/splash.nix`).

## end-track.flac

The start-up sound (`nixos/modules/boot-sound.nix`): the last three seconds
of the LosOS launch film's soundtrack, from 34 s (its bar 18) to its end,
with a 5 ms fade-in. The score was synthesized for the film from code, with
no recordings or samples, so nothing in it is anyone else's. It is 48 kHz,
24-bit stereo, at the film's mix (about -16 LUFS).
