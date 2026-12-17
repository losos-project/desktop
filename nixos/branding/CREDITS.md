# Where the boot screen and sound come from

## The salmon

The logo LosOS and LosOS Desktop boot behind, a live coho salmon cut out of
a NOAA Fisheries photo (Photo: NOAA Fisheries; its use does not mean that
NOAA endorses LosOS), is kept with its credit in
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
