# The Store

The Store is where you find and install apps the image doesn't carry, from
[Flathub](https://flathub.org), with [FlatPark](https://flatpark.org) as an
alternative remote of lower priority, so an app on both comes from Flathub.
[The LosOS remote](flatpak-remote.md) outranks both: it carries derisk,
its core apps and Danube, and the runtime under Flathub's ID, so an app
from any remote resolves its runtime to the patched copy there.
It is one of derisk's own apps,
`org.derisk.store` from `crates/derisk-store` in derisk, drawn like Settings
and Files, and the image ships no other store. It replaced Bazaar, whose GTK 4
window took neither scrolling nor clicks under derisk.

## What it shows

The front page leads with waiting updates, then what changed in your installed
apps, then the categories, then the newest release notes across Flathub, each
linking to its app.

Categories come from each app's AppStream data. An app goes in every main
category it names, such as `Game` or `Office`, and in the main category each of
its additional categories belongs under in the freedesktop menu specification,
so `ArcadeGame` lands in Games and `WebBrowser` in Internet. An app that names
no category goes where its keywords, name and summary point. Utilities, the
catch-all, comes last whenever an app names something narrower. Each category
page is split into sections by its apps' additional categories, such as
Arcade, Strategy and Emulators.

An app's page says what the app is, then what people think of it, then what
changed in its releases. Flathub has no ratings, so ratings and reviews come
from GNOME's [Open Desktop Ratings Service](https://odrs.gnome.org) (ODRS),
which GNOME Software also reads. The page shows the average, the star
distribution, and the five most helpful reviews in your language. The Store
asks only when a page opens and sends an all-zero user hash, because nothing
here writes reviews, so ODRS learns which app was viewed but not by whom.

Search matches names first, then keywords, then summaries and IDs, and every
typed word must match. Names, summaries, descriptions and release notes show in
your session's language where Flathub has a translation. An app's page
installs it, and once installed, opens, updates or removes it. **Refresh**
fetches the catalogue again and checks for updates.

## Where it installs

On a PC the Store installs apps on the host, into `/var/lib/flatpak`, by
running the `flatpak` command. An administrator installs, updates and removes
apps without a password. Anyone else gets an app they install for themselves
alone. They can update one that is there for everyone, but not remove it. Each
app opens under [Flatpak's sandbox](flatpak-apps.md), which keeps your files
and the rest of the computer from it.

## Opening a .flatpakref or .flatpakrepo

The Store is the default app for both file types, so opening one from Files or
a browser's downloads hands it to the Store. A `.flatpakref` names one app and
its source, and a `.flatpakrepo` describes a remote. The Store reads the title,
and for a remote its name. Then it runs `flatpak install --user --from` the
file, or `flatpak remote-add --user --if-not-exists --from` it, and shows the
installed apps. Both are per-user, because a file from a
web page shouldn't be added for everyone on the computer.

## How it reads the catalogues

flatpak keeps each remote's catalogue at
`/var/lib/flatpak/appstream/<remote>/<arch>/active/appstream.xml.gz`, with its
icons in `icons/64x64/` next to it, and refreshes it with
`flatpak update --appstream`, which any user may run. Inflated, Flathub's
catalogue is about 50 MB of XML with every string in dozens of languages, so
the Store streams it and keeps only what it shows. All of Flathub, over 3000
apps, loads in about half a second, and category and search pages lay out only
the rows on screen. [The installer](installer.md#the-stores-catalogue) has
already fetched Flathub's catalogue. FlatPark's is fetched once the installed
system is online. A system that has none, such as one installed
offline, fetches it the first time the Store opens.

Otherwise `flatpak-flathub-catalogue.timer` and
`flatpak-flatpark-catalogue.timer` keep them fresh
(`nixos/modules/flathub-catalogue.nix`), two minutes after a start and once a
day. Each remote is its own unit, so one hub that does not answer does not
hold the other. Without a network it tries again, after half a minute at first
and at most a quarter of an hour, until it gets through. It fetches nothing
while you have that remote disabled. When nothing changed, a fetch is about 40 kB.
Like the ad blocker's lists, it goes over whatever network there is, a metered
one too, and through Tor in [schizo mode](schizo-mode.md).
