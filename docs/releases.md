# Releases and GHCR

`nix build .#release` writes a flat directory:

```
losos-desktop_<v>_x86_64.efi                        the UKI sysupdate installs
losos-desktop_<v>_usr-x86-64_<uuid>.raw.xz          /usr for a sysupdate slot
losos-desktop_<v>_usr-x86-64-verity_<uuid>.raw.xz   its hash tree
losos-desktop_<v>_limine.efi                        Limine, signed as the UKI is
losos-desktop_<v>.linux, .initrd, .cmdline        the UKI's kernel, initrd and
                                                    command line, for Limine on
                                                    a BIOS PC
losos-desktop_<v>_x86_64.raw.xz                     the disk image
losos-desktop_<v>_x86_64-installer.iso              the installer (a link to
                                                    its store path, not a
                                                    second copy)
losos-desktop_<v>_x86_64-windows-installer.exe      the installer for Windows
SHA256SUMS
```

CI builds `.#release.handover` instead: the same files, but with the disk
image uncompressed and without `SHA256SUMS`. Signing changes the image, so the
`push` job signs it, then compresses it and writes `SHA256SUMS`. That way the
image is compressed once, not twice.

CI pushes the folder to GHCR with `oras`, as one OCI artifact.
Alongside the individual files, the OCI artifact carries
`initial-update.tar.xz`: the signed manifest and only the files named by
the sysupdate transfers, with update payloads individually XZ-compressed
before they are bundled into the XZ archive. The installer downloads this
single archive for the initial version and extracts to a scratch partition
on the target disk instead of tmpfs; the archive and extracted files are
removed after installation. sysupdate cannot fetch from an OCI registry
itself, but a deployment of [`proxy/`](binary-cache.md) serves the
individual file layers to installed systems. The publish job then creates a
GitHub release for that run, tagged with its cadence and version.
Version `20261010.175322` becomes `nightly-20261010T1753` for a nightly, which
is marked as a [prerelease](#release-cadences). The release carries the
update images, the disk image, the installer ISO and the
[Windows installer](windows-installer.md). The signed manifest goes beside
them as `SHA256SUMS-x86_64` and `SHA256SUMS-x86_64.gpg`. The architecture
stays in the names because installed systems ask for them.
`SHA256SUMS-x86_64.sig` is the signature on the same manifest by the
[release key](provisioning/release-key/README.md), whose public half is
`nixos/keys/release-signing.pem`. A release that cannot be signed with it is
not published.

GitHub rejects a release asset of 2 GiB or more, and `/usr` and the disk
image are larger than that. So such a file is uploaded in 2000 MiB parts,
starting at `<file>.part-00`. `cat <file>.part-* > <file>` gives back the
file that its line of `SHA256SUMS-x86_64` names. sysupdate cannot read that
as a channel, so an image reads the release through its own service that
joins the parts as it streams them, described
[below](#updating-from-github-releases).

The installer ISO does not pin the version it was built with. It installs the
newest release of its channel over the network, from the same update source an
installed system uses, or the release on a release disk. [The
installer](installer.md) has the details.

> [!NOTE]
> A release is created once and never edited, so the repository can make
> releases immutable. A re-run of the same commit finds its tag taken and
> publishes nothing. There is no moving `nightly` release: GitHub refuses to
> reuse the tag of a deleted immutable release, so it could not be replaced.

> [!IMPORTANT]
> Publishing needs the secret `RELEASE_TOKEN` in the `secure-boot`
> environment: a fine-grained token for this repository alone, with Contents
> and Workflows write. GitHub lets a job's own token release a commit only
> while each of its workflow files is still the same on some branch, and
> answers 403 otherwise. A build takes hours, so main has often changed one by
> then. Without the secret the job uses its own token and can fail that way.

> [!NOTE]
> Releases are published one at a time, by `.github/workflows/publish.yml`.
> GitHub accepts a release's tag only while its commit is the one last deployed
> to the `secure-boot` environment, so that file's `deploy` job makes that
> deployment right before `publish` needs it. To try a failed release again,
> re-run `deploy`, which runs `publish` after it. A re-run of `publish` alone
> can be refused if another release went out in between.

## Attestations

Two attestations say where a release's files come from. Both are public, and
neither needs a key that someone could steal.

| Attestation | Made by | What it says |
| ----------- | ------- | ------------ |
| Build provenance | `push` in `ci.yml`, with [actions/attest](https://github.com/actions/attest) | The commit, the workflow and the run that made the file |
| Release | GitHub, when a release is published | The file belongs to this release, which nobody can change any more |

The first covers every file of a release, split files part by part, and the
manifest with its signatures. It is made in the job that signs the files, so it
covers them as they are released. `tools/release-subjects` lists them. The
certificate behind it is for that run alone and lasts ten minutes. The second
comes with immutable releases, and GitHub lists it among the release's files.

```bash
gh attestation verify <file> --repo losos-project/desktop
gh release verify-asset <tag> <file> --repo losos-project/desktop
```

Attesting is tried three times. If it still fails, the release goes out
without build provenance, the run has a warning, and the release's notes leave
out the first command. Releases from before January 2027 have none either.

### What a PC checks

Before anything is installed, an installed system, [the
installer](installer.md) and the [Windows installer](windows-installer.md) ask
for GitHub's attestation of the release's `SHA256SUMS`. That file names every
other file of the release by its hash. The release is refused unless an
attestation

- was signed by the certificate GitHub uses for releases, which leads to the
  root in `nixos/keys/attestation-root.pem`,
- carries a time, signed by GitHub, at which that certificate was valid,
- is about a release of this repository, by the number GitHub knows it by,
- and names exactly this `SHA256SUMS-x86_64`.

This comes after the two signatures and does not replace them. Somebody who has
both signing keys would still have to publish the release here, where everyone
sees it and nobody can take it back. A missing attestation stops the update
just as a wrong one does, and the PC tries again with the next check.

The attestation itself is public and not secret, so it may come from anywhere.
A PC asks the documentation site first, at
`updates/attestations/<SHA-256 of SHA256SUMS>.json`, and then GitHub, which
answers 60 questions an hour from one address:

```bash
curl "https://api.github.com/repos/losos-project/desktop/attestations/sha256:$(sha256sum SHA256SUMS-x86_64 | cut -d ' ' -f 1)?predicate_type=release"
```

GitHub changes the certificates below its root about twice a year. The site's
copy brings the current ones along, and the image has those from when it was
built, in `nixos/keys/attestation-certificates.pem`. The weekly lockfile job
renews that file. None of them are trusted by themselves. The root is valid
until August 2033, and an image with its successor has to reach PCs before
then.

`losos.release.attestation` holds all of this. A fork gets no check until it
sets `repositoryId`, which needs immutable releases turned on first:

```bash
gh api repos/OWNER/NAME --jq .id
```

A PC that updates from a proxy (`losos.update.baseUrl`) does not make this
check, and neither does an image without the release key.
`src/losos-attestation` is the code that checks, with a real attestation of
GitHub's among its tests, and `nixos/tests/update-attested.nix` tries forged,
wrong and missing ones.

## Release cadences

Every release belongs to one of four cadences, and its tag says which:
`nightly-`, `weekly-`, `monthly-` or `yearly-`, then the version's
`<YYYYMMDD>T<HHMM>`. A nightly is a prerelease. A weekly, monthly or yearly
release is a full release, and only a yearly one is marked as the
repository's latest release on GitHub.

No release goes out unless its image starts. CI's `start` job starts it twice
under UEFI and twice on a legacy BIOS, and waits for the first-boot setup, then
for the login screen (`nixos/tests/start.nix`). If that fails, nothing is
pushed or published, and the run is red.

A push to main publishes a nightly once its build finishes. The next push
does not stop a job that has started: it waits, and if more pushes follow,
only the newest one stays waiting. A push that leaves the image alone builds
none. So once a day `.github/workflows/cadence.yml`
starts `ci` on main for a nightly that waits for no push, unless main's newest
commit is released already. It then lists the repository's releases and checks
each slower cadence. If that cadence's newest release came out in an earlier
ISO week, month or year than today, or there is none yet, it starts `ci` on
the newest nightly's tag for that cadence. So a weekly comes out on Monday and
a monthly on the 1st. If that cadence has already released the newest nightly,
it waits for the first day after that with a nightly it has not released yet.

The year's first nightly becomes both January's monthly and the yearly. They
start on the first day after it is out. If it turns out to have a fault, start
`ci` by hand on a better nightly's tag, once for each of the two, and the
schedule leaves that month and year alone.

A run for a slower cadence builds the same commit again with `LOSOS_CHANNEL`
set to the cadence, which `nixos/desktop.nix` reads as `losos.channel`. Every
package comes from the cache, and only `/usr`, the UKI and the images built
from them change, because the cadence a system follows by default is part of
`/usr`. A system installed from a weekly release's ISO or disk image therefore
follows the weekly releases. A cadence whose run failed has no release for that
period yet, so the next day starts it again. If the newest nightly is a week
old and main has newer commits, the builds are failing and no cadence has
anything to release, so `cadence` itself fails.

A weekly, monthly or yearly GitHub release is that channel's promotion of
one nightly, the same commit, not a newer one. Its tag stays
`<cadence>-<stamp>` of the nightly's version. The files are already named
with that version, and cadence.yml and the site index match the stamp. The
title says what the tag does not: `LosOS weekly of nightly 20261023.142615,
promoted 2026-10-26 · Conventional Combine`. The notes name the source
nightly, the commit, the nightly's build time, and when this release was
promoted. The date in the version and in the tag is the nightly's build.
`/usr` and the UKI are rebuilt from that commit with this cadence as the
channel a system installed from the release follows. The packages are the
nightly's.

A nightly's title stays `LosOS nightly <version>`. Only a nightly is a
prerelease. A weekly or monthly is a full release and is not marked as
GitHub's latest release. Only a yearly is.

A run of `ci` started by hand, from Actions, ci, Run workflow, takes a
cadence and an optional title, such as `LosOS 2027`. On `main` or a nightly's
tag it releases the commit it ran on for that cadence and moves that cadence's
tag in GHCR, `images:<cadence>-<arch>`, to it. On any other branch or tag it
only builds and tests. A title passed in is used as given. The notes still say
when a weekly, monthly or yearly release is a nightly promoted.

CI also gives each release made without a title a name. The name is an
adjective and a verb that start with the same letter, such as "Quiet Queue",
picked at random from the [Oxford 3000 and
5000](https://www.oxfordlearnersdictionaries.com/wordlists/oxford3000-5000)
word lists. It goes after a ` · ` in the release's title. A verb that an
earlier release's name used is not picked again until every verb has been
used. If the word list cannot be fetched, the release is published without a
name.

derisk and mcsapi release on the same cadences, each through its own
`.github/release`: every commit on its default branch that passes CI is a
nightly, and at 02:17 UTC the newest nightly becomes the weekly, monthly or
yearly release that is due, with the same commit and files, since nothing
in them depends on the cadence. Their releases are named the same way, from
their own earlier names. Every Monday the OS's lockfile update moves its
derisk and mcsapi inputs to their weekly releases ([Keeping the pins
current](trust.md#keeping-the-pins-current)).

## Choosing a cadence

Settings, System, Updates offers the cadence the machine follows and the
faster ones. From slowest to fastest they are yearly, monthly, weekly and
nightly. The choice applies to the whole machine. In a terminal it is `losos-update-channel set <cadence>`. Both
start `losos-update-channel@<cadence>` through `losos-system`, so that polkit
asks an administrator first, and the unit writes the choice to
`/var/lib/losos/update-channel`. `losos-update-channel` on its own prints the
cadence the machine follows, which is the image's own until someone picks
another. The update
source below reads that file again for each request, so a new choice applies
from the next update. derisk's Flatpaks follow it
[from a remote for each cadence](flatpak-remote.md#channels), at once.

A machine cannot go back to a slower cadence. sysupdate never installs a
version older than the one running, so the machine would get no updates until
that cadence had a newer one, which for the yearly can take a year. The command
and the unit refuse a slower cadence, and a slower one in the file counts as no
choice. Installing LosOS again from a slower cadence's release is the way back.

A factory reset forgets the choice, and the machine then follows the cadence of
the release it runs. After an update that is the one it followed before the
reset. Someone who picked a faster cadence and has not updated since has to pick
it again.

![CI pushes store paths, releases and compiler caches to GHCR; the proxy redirects Nix, sysupdate and CI to GHCR's storage; each nightly is also a GitHub release](images/binary-cache.svg)

The `/usr` halves are cut out of the finished disk image at the offsets
repart reported, not built a second time, so the bytes sysupdate installs are
the bytes the image boots. Each file name carries its partition's UUID, which
sysupdate reads with `@u` and gives to the partition it writes. The initrd
finds `/usr` by the UUIDs repart derived from `usrhash=`. A slot that kept
the random UUID repart created it with would hold the right bytes and still
never be found.

## The channel index on the site

The documentation site on GitHub Pages carries each channel's newest release
as a file, `updates/<channel>/<arch>/index`. `website/release-index.js`
writes it when the site is built. It has one line per file sysupdate would
ask a channel for, with the name, the size, and the release asset URLs the
file is made of. So the `SHA256SUMS` line points at `SHA256SUMS-<arch>`, and
a split file lists its parts in order. A channel's newest release is its
cadence's newest release by tag. The site reads as many pages of the API as
it takes to find it, since a yearly release sits behind hundreds of
nightlies.

```
SHA256SUMS 1096 https://github.com/<repo>/releases/download/nightly-20261016T1200/SHA256SUMS-x86_64
losos-desktop_<v>_usr-x86-64_<uuid>.raw.xz 2621440000 https://...raw.xz.part-00 https://...raw.xz.part-01
```

`docs.yml` builds the site when the docs change, and the publish job starts
it once a release is up, so the index moves to a release only after the
release has every file. Pages serves files and nothing else, which is why
the index lists URLs instead of redirecting to them. Nothing in it is
trusted. Whatever reads it still checks `SHA256SUMS`'s signatures and each
file's hash.

## The list of signed releases

The site's index moves only when the site is built again. That build waits for
a runner and can fail, and until it is done every machine that asks the site
misses the release. So the publish job also adds each release to a list in a
database at [Neon](https://neon.com), and a machine asks both and takes the
newer release of the two. Each does without the other when it is down.

The list holds only releases that the [release
key](provisioning/release-key/README.md) signed: the tag, the version and, for
each file, the name, the size and the addresses on GitHub.

| Address | Answer |
| ------- | ------ |
| `/` | The newest 100 releases, as JSON |
| `/<channel>` | The same for one channel |
| `/<channel>/index` | The channel's newest release, in the lines of the site's index |

Anyone may read it at the address in `nixos/modules/release-list.txt`. A
[Neon Function](https://neon.com/docs/compute/functions/overview) answers
there (`tools/release-list/function/`). It reads the database through Neon's
Data API, whose own address it keeps to itself. It keeps an answer for an
hour, because the free plan does not let the database run all day, and stops a
caller after 120 requests in a minute. It writes down no caller's address,
though Neon sees it, as GitHub does.

The function cannot change the list, and neither can anyone who breaks into
it. To add a release, the publish job sends a token that GitHub signs for that
job alone. The function passes it on, and the database itself checks that it
is for `publish.yml`, in this repository, on main or a nightly's tag
(`tools/release-list/schema.sql`). So nobody keeps a password, and CI needs no
secret. Nobody can change or remove a release on the list, except through the
project's account at Neon. If that account were taken over, machines would
still install only what the release key and the update key signed.

`tools/release-list/publish.ts` does the adding. It compares the list with the
newest 100 releases on GitHub and adds every signed one that is missing, so
what one job could not add comes with the next. `--dry-run` prints them
instead. When it fails, the release is out all the same.

Nothing deploys the function by itself. After a change to it,
`tools/release-list/build function.zip` makes the file that is deployed as
`releases` on the main branch of the Neon project `losos-desktop-releases`.
The database's password that Neon gives every function is replaced there with
a word of no use, in `DATABASE_URL`, `DATABASE_URL_UNPOOLED`, `PGHOST`,
`PGHOST_UNPOOLED`, `PGUSER`, `PGPASSWORD` and `PGDATABASE`.

A fork's releases are on no list, so its machines ask its own site. To keep a
list of its own, a fork runs `schema.sql` with its repository's ID and sets
`losos.update.list`. `null` turns the list off.
## Knowing that a release is the newest

A signature on a release says that it is LosOS's, not that it is the newest.
The list above helps when the site is behind. Someone who can answer for both,
or for the site while the list is cut off, could still go on showing a machine
an old release. sysupdate would find nothing newer and report success, so the
machine would miss every fix without a word.

So once a day, when `cadence.yml` starts `docs.yml`, `.github/workflows/newest.yml`
signs which version is each channel's newest, and when it was asked. The site
carries that beside the index, as `updates/<channel>/<arch>/newest`:

```
losos-desktop newest
channel nightly
version 20270101.174438
signed 1798880400
```

`newest.sig` is its signature by the
[release key](provisioning/release-key/README.md). `tools/sign-newest.ts` makes
both, and only for a release whose manifest that key signed.

`losos-update-confirmed.service` (`nixos/modules/update-confirmed.nix`) reads it at
each start and every six hours, or every 15 minutes while that fails. It
remembers the newest time at which the file named a version that is already
here. An icon in the top bar says so when

- that was more than `losos.update.confirmedWithin` days ago, seven unless set
  otherwise: releases that are hidden, a site that stands still, updates that
  keep failing, or a week without a network. An old file sent again changes nothing, because
  the time in it is signed too.
- the system that runs is older than one that has run on this machine before,
  which is so after going back in the boot menu and after someone else did.

Nothing is stopped or changed by it. `systemctl status losos-update-confirmed`
says the same in words. An image without the release key has no such check.

## Updating from GitHub Releases

An image built without `LOSOS_PROXY_URL` updates from the newest GitHub
release of the cadence it follows. Its sysupdate transfers read
`http://127.0.0.1:8485/`, set as `losos.update.baseUrl`. There a socket,
`losos-update-source.socket` from `nixos/modules/update-source.nix`, starts a
short script for each request. The script reads the channel's index from
`losos.update.index`, with the machine's cadence in place of `{channel}`, and
from the list above, `losos.update.list`. When they name different releases,
it takes the newer one, by the version in the manifest that the release key
signed and not by what the list says (`nixos/modules/update-newest.nix`). It
also refuses an address on the list that is no release of that cadence in
`losos.release.repository`. Then it finds the name asked for, and streams the release assets listed for it one
after the other with curl. A connection that breaks is resumed from the byte
where it stopped, up to ten times per part. sysupdate gets `SHA256SUMS`, its
signature and whole files under one URL, as from any channel. It checks the
signature against the image's key in `/etc/systemd/import-pubring.pgp`, the
only one it accepts, and checks every file against its line. Every file comes
from GitHub.

sysupdate knows nothing of the
[release key](provisioning/release-key/README.md), so the script checks that
signature. On an image that carries the key it downloads `SHA256SUMS` and
`SHA256SUMS.sig` first, and passes the manifest on only when the key signed
it and [GitHub attested it](#what-a-pc-checks). Otherwise sysupdate gets an
error, nothing is installed, and
`journalctl -u 'losos-update-source@*'` says why.

If a download still fails, it leaves its slot marked partial, and sysupdate
will not install over a partial slot. Both units that run sysupdate
(`systemd-sysupdate-update.service`, which the timer and `losos-system update`
start, and `sysupdated`, which Settings uses) vacuum such slots before they
start, unless the other one is running, so the next try downloads that version
again. `losos-system update` returns when the update has ended, with an error
if it failed.

[The installer ISO](installer.md) reads the site's index itself when it installs
from the channel, which it does when the backend finds no release of the ISO's
own version. It fetches the parts listed there with aria2, as it does for a
release. The [Windows installer](windows-installer.md) also reads the index
itself, downloads each part with resume, and joins the parts before it checks
the file.

The index is read again for each request, so a release published in the
middle of an update can change it between `SHA256SUMS` and the files that
manifest names. Every file name carries its version, so the older release's
files are then not found. That attempt fails, and the next timer run starts
over from the new manifest.

Systems installed from an image that names a proxy keep reading that proxy.
The URL is part of `/usr`, so only an update from that proxy, or a reinstall,
moves them to GitHub Releases. Their sysupdate transfers name the proxy's
`/updates/<cadence>/<arch>/` for the cadence they were built for, so
Settings' choice does not move them, as [What is not done](not-done.md)
notes.
