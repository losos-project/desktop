# The Store

The Store is where you find and install apps the image doesn't carry, from
[Flathub](https://flathub.org), with [FlatPark](https://flatpark.org) as an
alternative remote of lower priority, so an app on both comes from Flathub.
[The LosOS remote](flatpak-remote.md) comes before both: it has derisk and its
apps, and hardened copies of the runtimes that apps from Flathub and FlatPark
need.
It is one of derisk's own apps,
`org.derisk.store` from `crates/derisk-store` in derisk, drawn like Settings
and Files, and the image ships no other store. It replaced Bazaar, whose GTK 4
window took neither scrolling nor clicks under derisk.

## What it shows

The front page leads with waiting updates, then what changed in your installed
apps, then the newest release notes of other apps across the remotes, each
linking to its app. The categories are in the sidebar. Press one to open all of
its apps and unfold its sections, each with its number of apps. Press it again
to fold it.

![The Store's Productivity page with its apps in two columns. In the sidebar Productivity is unfolded: All, then its sections, such as Finance and Email, each with its number of apps. The other categories are folded](images/store-category.png)

Categories come from each app's AppStream data. An app goes in every main
category it names, such as `Game` or `Office`, and in the main category each of
its additional categories belongs under in the freedesktop menu specification,
so `ArcadeGame` lands in Games and `WebBrowser` in Internet. An app that names
no category goes where its keywords, name and summary point. Utilities, the
catch-all, comes last whenever an app names something narrower. The sections of
a category are its apps' additional categories, such as Arcade, Strategy and
Emulators. One with fewer than three apps is not listed.

An app's page names its developer, with a check mark beside the name when the
remote has verified them, and shows the app's categories as labels. Below its
screenshots, About has the first paragraph of the description, and **Show more**
opens the rest. Then come what people think of the app, what changed in its
releases, and what it may use on this computer. **Details** is folded until you
press it: the size of the download, the disk space it takes, runtime and age
rating. The details have the version only when the releases don't name it. The
sizes and what it may use come from `flatpak remote-info`, the rest from its
remote's catalogue, which the page names once. A screenshot is downloaded when
its page is open, and only from the server of one of your remotes. Flathub has
no ratings, so ratings and reviews come from GNOME's [Open Desktop Ratings
Service](https://odrs.gnome.org) (ODRS), which GNOME Software also reads. The
page shows the average, the star distribution, and the five most helpful reviews
in your language. The Store asks only when a page opens and sends an all-zero
user hash, because nothing here writes reviews, so ODRS learns which app was
viewed but not by whom.

Search matches names first, then keywords, then summaries and IDs, and every
typed word must match. Names, summaries, descriptions and release notes show in
your session's language where the catalogue has a translation. An app's page
installs it, and once installed, opens, updates or removes it. **Refresh**
fetches the catalogue again and checks for updates.

## Who makes an app

A click on a developer's name opens their profile: their picture, what they say
of themselves, their accounts, and what they posted there, newest first. On a
forge such as GitHub, GitLab or Codeberg that is their releases and activity.
Elsewhere it is their posts, on Mastodon, Bluesky or their website's feed.
Links open in your browser. The name is plain text where there is nowhere to
look.

![AbiWord's page in the Store, with the developer's name and a mark beside it, the Install button and a picture of the app](images/store-app.png)

The search starts from the app's ID read backwards: `io.github.someone.App`
leads to `github.com/someone`, and `com.example.App` to `example.com`. It goes
on to the accounts which that page names as its own, then to the proof that the
remote has of the developer and to the links in the app's catalogue entry. An
app of GNOME or KDE leads to the project. Where the remote has not verified the
developer, an account is shown only when it or the website names the app. The
Store never guesses from a similar name.

The Store asks these sites only after the click, and they see your address as
they would in a browser. It keeps nothing of a post but plain text, its picture
and its link. The picture is decoded in a process that reaches neither your
files nor the network. The code is `crates/derisk-profiles` in derisk.

## Where it installs

On a PC the Store installs apps on the host, into `/var/lib/flatpak`, by
running the `flatpak` command. An administrator installs, updates and removes
apps without a password. Anyone else gets an app they install for themselves
alone. They can update one that is there for everyone, but not remove it. Each
app opens under [Flatpak's sandbox](flatpak-apps.md), which keeps your files
and the rest of the computer from it.

## Opening a package

The Store is the default app for every kind of [package](packages.md): `.exe`,
`.msi`, `.msix`, `.apk`, `.ipa`, `.dmg`, `.pkg`, `.deb`, `.rpm`, `.flatpak`, an
installer's `.iso`, and an archive with one of them in it. It shows what the
file is, which system it is for, what it can reach there, and what it takes if
that system isn't set up. The button hands it over; without the system it says
"Set up Ubuntu" and does that first. The Store learns all this from
`losos-packages about` and doesn't read the file itself.

## Opening a .flatpakref or .flatpakrepo

The Store is the default app for both file types, so opening one from Files or
a browser's downloads hands it to the Store. A `.flatpakref` names one app and
its source, and a `.flatpakrepo` describes a remote. The Store reads the title,
and for a remote its name. Then it runs `flatpak install --user --from` the
file, or `flatpak remote-add --user --if-not-exists --from` it, and shows the
installed apps. Both are per-user, because a file from a
web page shouldn't be added for everyone on the computer.

## How it reads the catalogues

The Store has no remote's name, address or folder in its code. It asks flatpak
which remotes there are, where its installations are and which architecture
this is, and shows the apps of every remote that lists them. An app that two
remotes have is shown once, from the one flatpak looks in first. An installed
app that no catalogue lists, as derisk's own, has the name and icon of its menu
entry.

flatpak keeps each remote's catalogue at
`<installation>/appstream/<remote>/<arch>/active/appstream.xml.gz`, with its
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

## Apps for other systems

The Store's sidebar has a page for each system LosOS runs in a guest. One whose
apps are listed here unfolds into their categories. The apps come from these
places:

| System | Listed here | Searched when you ask |
| --- | --- | --- |
| [Android](android-apps.md) | F-Droid, IzzyOnDroid | AppGallery, Google Play |
| [Windows](windows-apps.md) | winget's packages | |
| [macOS](macos-apps.md) | Homebrew's casks | Mac App Store |
| iPhone, iPad, Apple Watch, Apple TV | | that device's App Store |

`losos-catalogues` (`src/losos-catalogues`) does all of it. A timer fetches the
four lists two minutes apart from Flathub's, once a day, into
`/var/lib/losos-catalogues`, in the same AppStream form Flathub uses. The Store
reads them there, so browsing and searching them tells nobody anything.

The other stores have no list to fetch, only a search. The Search menu has
**Also search** with an entry for each, and all are off until you pick them: a
store that is on learns what you type. On the page of a system without a list,
its App Store is searched without pressing anything.

### Which apps are listed

Only apps with a window are listed, and each app once. Command-line tools,
drivers, libraries, plug-ins, runtimes and fonts are left out
(`src/part.rs`). How sure that is depends on what a list says:

| List | What decides |
| --- | --- |
| Flathub | It names each app's type. |
| Homebrew | It names what a cask installs. For a cask with only the maker's own installer, the name and the description decide. |
| winget | It has no field for this. The name, the tags, whether Windows lists the program among the installed apps and whether it adds commands to the terminal decide (`src/winget/window.rs`). |
| F-Droid, IzzyOnDroid | They do not say whether an app has an icon to open. The app's ID, name and summary decide. |
| Google Play, AppGallery, Apple's stores | They have only apps. |

So some mistakes remain. From winget, some servers, background programs and
terminal programs without tags are still listed, and a few small tools with a
lower-case name are not.

Several versions of one app, such as a beta, a long-term version or one for
each language, are one entry (`src/edition.rs`): the one its maker names
without an addition, or else the newest.

### Icons

An app has the icon theme's picture of it, which is Papirus's unless you chose
another theme, and else its own icon. For another system's app the maker has to
match as well as the name, so that two apps with one name don't share a picture.
Homebrew's list has no icons: its apps get the picture that the same app has on
Flathub, or their first letter.

### An app's page

An app that several stores have is shown once, and its page has a button for
each store. **Install** downloads the file from the store you picked, checks it
and hands it to the guest:

- F-Droid's and IzzyOnDroid's lists are signed, and their signing keys are in
  this repository. The list has each file's SHA-256.
- winget's list and Homebrew's have a SHA-256 for each installer. Homebrew's
  has none for some apps, and their page says so under Details.
- Google Play and AppGallery give a SHA-256 with each download. If another
  store here has the same Android app, its signing key has to match as well.

The screenshots of Android apps come through `losos-catalogues screenshot`,
which downloads only from the store the app is in, and through Tor when that is
on.

If the guest is not set up yet, the Store offers to set it up. A store's own
app in the guest does the rest where the Store can't: a paid app of Google
Play's, or any app of the Mac App Store's, opens there, and you sign in and pay
there. LosOS never sees that password.

### Google Play

The Store asks Google Play as a phone does that nobody has signed in to, with
the virtual Pixel's own description. The code is ported from
[gplayapi](https://gitlab.com/AuroraOSS/gplayapi), which Aurora Store is built
on, and keeps its licence, GPL-3.0-or-later. It uses no shared account and none
of Aurora's servers. Google gives free apps to such a phone. Google's terms
do not allow programs other than its own to do this, so Google may stop it at any
time. Apps that ask Google whether the phone is genuine (Play Integrity) can
still refuse to run.

### AppGallery

Huawei's store has some apps, such as banks', without Google. It is asked for
the country your time zone is in, and needs no account either.

### iPhone, iPad, Apple Watch and Apple TV

Apple encrypts the apps in these stores for the device that downloads them, and
LosOS's guests can't decrypt them. Their pages say so under "Has problems",
before you download or pay for anything.

## Through Tor

**Through Tor** in the Search menu is a switch for the whole computer. While it
is on, a Tor client on this computer (`losos-store-tor.service`) carries the
lists, the searches, the icons and the downloads of apps for other systems.
Each server gets a circuit of its own, so an exit that sees one does not see
the rest. `losos-catalogues` then connects no other way: when a store refuses
Tor, or Tor is not running, the Store shows that and does not try again
directly.

The Store reads [developers' profiles](#who-makes-an-app) through the same
client. It asks `losos-catalogues proxy` where that is, and reads nothing when
it gets no answer.

Flathub's apps are not part of it, because flatpak downloads those itself, nor
is what a guest's own store does. Turning it on or off starts
`losos-store-tor@on.service` or `@off` through
[`losos-system`](system-control.md), which the person at the screen may do
without a password.

## Which apps were tested

An Android app's page says "Works", "Has problems" with the reason, or "Not
tested yet". [Testing Android apps](android-app-trial.md) is how LosOS's CI
finds out.
