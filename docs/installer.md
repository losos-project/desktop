# The installer

The pm tree's installer was `systemd-sysinstall`, new in systemd v261.
nixpkgs 26.05 shipped 260.4, so the installer does the same job by hand with
the same tools. nixos-unstable now carries 261, so sysinstall is available,
but the installer has not moved onto it yet. The installer is its own small
live system, `nixos/installer/`, on its own ISO, and
`nixos/modules/installer.nix` evaluates it from the OS's configuration.

> [!TIP]
> A machine that keeps Windows uses the [Windows installer](windows-installer.md)
> instead, which installs the same release beside it.

Under UEFI, the ISO's appended FAT partition holds Limine as
`EFI/BOOT/BOOT<ARCH>.EFI`, which chainloads the installer's UKI from that
partition. A legacy BIOS starts it too, through Limine's CD boot
image, from a disc or a USB stick. Either way, [Limine's menu and the
Plymouth splash](boot-loaders.md#the-installer-iso) after it look as they do
on an installed system, and Plymouth says "LosOS Desktop installer". The initrd then mounts the ISO by its volume
label, and the Nix store from a squashfs on it.

The live system runs NetworkManager with NixOS's defaults, as the installed
system does. NetworkManager runs DHCP on every wired port, built in or USB,
as soon as a cable is plugged in, at boot or later, and prefers it over
Wi-Fi when both are up. A machine with a cable in is online without being
asked anything. Otherwise derisk scans for a Wi-Fi network and joins it
through NetworkManager with `nmcli`. Of the firmware NixOS would add, only
`linux-firmware` is on the medium, because most Wi-Fi cards do not start
without it, and the NVIDIA driver's GSP firmware when a supported card is
present. The live medium also runs the same `losos-hardware` rules and open
NVIDIA stack as an installed session (`nixos/installer/drivers.nix`,
[Drivers](drivers.md)), so Turing-and-newer cards such as a GTX 16xx are not
left on nouveau while derisk runs the GLES compositor. CUDA and NVIDIA's
video libraries are left out: the installer uses neither, and with them the
ISO passes the 2 GiB GitHub allows a release file.

![The installer's Disk page, listing the one disk it may install to, and the Are you sure? page, which names the disk once more behind an Erase and install button](images/installer-pages.png)

The installer is `derisk installer` on tty1, a logind session run as root,
with a root shell on tty2 for anything it does not cover. It draws the same
pages first-boot setup uses, so it works with a mouse, a touchscreen or a
small screen. It starts `losos-installer serve`, from
`src/losos-installer`, as its backend and talks to it in JSON lines on stdin
and stdout. derisk owns the screen and the network, and the backend owns the
disks. The Network page shows each wired port as having no cable, getting an
address, or online, and is skipped when the machine is already online. Then
the backend lists the disks. It leaves out the disk the ISO booted from and
refuses any disk it did not list. Before anything is touched, the installer
names each chosen disk, its size and the source once more, behind an "Erase
and install" button. Several disks can be picked
([Installing onto several disks](#installing-onto-several-disks)). Before anything on the disk is changed, it checks
that a release can be read: the registry image for this installer, or the
channel index when that image is not published. A server that cannot be
reached or that refuses the download stops the install here, and the
failure page says so without naming the tools. Then:

1. The installer releases anything still using the chosen disk (swap,
   mounts, active volume groups and open LUKS devices on it), wipes the
   disk's old partition table and tells the kernel to forget its partitions.
   The kernel still refuses while something on the disk stays busy, and
   that stops the install before anything is written, on this disk and on
   any other picked with it: all of them are released and checked before the
   first is wiped. This step matters
   because repart adds the new ESP to the kernel itself to format it, and it
   could not do that while the kernel still knew an old partition with the
   same number.
2. `systemd-repart --empty=force` lays out the ESP, with the files
   `limine.nix` puts on the image's ESP copied in (Limine, a first menu with
   no entries, and its wallpaper), a BIOS boot partition
   for Limine, and both
   `/usr` slots at full size, labelled `_empty`. sysupdate refuses a disk
   with only one slot. These are `disk.nix`'s own definitions, so the disk is
   laid out the way the installed system expects to find it.
3. The installer reads the channel's [index](releases.md#updating-from-github-releases)
   and fetches the newest release's files with `aria2c`, into an ext4 scratch
   partition created in the target disk's free space rather than tmpfs or RAM.
   It serves them on 127.0.0.1 to `systemd-sysupdate update`, which checks
   the signed `SHA256SUMS` and every file against it, and writes the slots.
   The transfer definitions are `update.nix`'s, aimed at the chosen disk
   instead of `auto` and at the new ESP, mounted under `/run/losos-installer`.
   The installer first unmounts the ESP, and only then does
   `losos-limine-menu` write Limine's menu from the UKIs now on the disk and,
   Limine's boot code into the MBR and the BIOS boot partition, so
   the disk starts on a legacy BIOS as well. It reads the FAT with mtools on
   the raw disk, which does not see files written through a still-mounted
   ESP; run earlier, it wrote a menu with no entries. It now refuses to write
   a menu with no boot entries, so such an install fails with an error instead
   of booting to Limine's "config file contains no valid entries".
4. The installer fetches [the Store's catalogue](#the-stores-catalogue) and
   makes root, `/home` and swap from `disk.nix`'s definitions, with the
   catalogue in root.
5. The machine reboots into the installed system. Without a catalogue, its
   first boot creates root, `/home` and swap, the same way an image written
   with `dd` does. With a [PIN at startup](#asking-for-a-pin-at-startup) or
   more than one disk, the installer has made them either way.

![derisk installer talks JSON lines to losos-installer serve, which runs systemd-repart, then systemd-sysupdate from the channel or a LOSOS-RELEASE disk, then reboots; the disk ends with the ESP, BIOS boot and slot A written, slot B laid out empty, and root, home and swap made by the installer's last step or, without the Store's catalogue, by the first boot](images/installer.svg)

So an install is an update into an empty slot, from the newest complete
release on the channel configured in the ISO. A nightly ISO installs the
newest nightly; a weekly ISO installs the newest weekly. The installed system
then follows its configured channel.

The ISO carries only the installer, not the system it installs, so an install
needs a network or a [release disk](#installing-without-a-network). It has no
live desktop to try first either. A copy of the release and a live desktop
together made the ISO about 29 GB.

An installer that is told its own release (`--release-repo`) pulls the
architecture-specific OCI artifact from GHCR with
`oras`, without a hosted proxy or GitHub release-asset downloads. CI publishes
each version as `images:<channel>-<version>-<arch>` and moves
`images:<channel>-<arch>` to the latest complete artifact. The installer
prefers the ISO's exact version and falls back to the current channel artifact
when that version is not published (as with branch builds). It checks the
[release key's](provisioning/release-key/README.md) signature on the artifact
and GitHub's attestation once it is pulled, which is after the disk is
partitioned. The OCI artifact contains both the individual release layers used
by the update proxy and an `initial-update.tar.xz` layer for a fresh
installation.

The initial archive carries the architecture-specific `SHA256SUMS` and
`SHA256SUMS.gpg`, plus only the files selected by the sysupdate transfer
definitions. Payloads are XZ-compressed individually before being bundled
into the XZ archive; existing `.raw.xz` images retain their compression.
The installer streams the archive listing to validate that it contains only
the expected flat regular files, then extracts onto the target disk's scratch
partition and decompresses in place. The archive is removed before the
additional XZ layers are expanded, avoiding tmpfs and a second full copy in
RAM. It verifies the original payload hashes and signed manifest before
sysupdate writes the initial version. The scratch partition and every staged
update file are removed when installation completes, including after an
installation error. Subsequent updates continue to use the machine's
configured channel.

The files must be stored before sysupdate can read them: `/usr` is over 3 GiB,
and the live system's memory cannot hold it on every machine. The disk being
installed has the room. Until root, `/home` and swap are made, everything after
the `/usr` slots is free. So repart adds an ext4 partition
labelled `losos-download` there, sized for the selected files plus some room,
and aria2c (or ORAS) fetches the files into it. Once sysupdate has written the
slots, the installer wipes and deletes the partition, and the free space is
there for them.

The installed system then updates from the channel like any other. The
repository comes from `GITHUB_REPOSITORY` in CI, as
`losos.release.repository`, so a fork's ISO reads the fork's releases. The
image used to be its own installer, with a second UKI that booted it into a
tmpfs root and copied its own `/usr` with `CopyBlocks=`. That is gone, along
with the `losos.install` condition it needed in `disk.nix`. When nixpkgs
reaches v261, the installer should be compared against `systemd-sysinstall`
again.

## The pages derisk draws

`derisk installer` and [`derisk setup`](first-boot.md) run on the bare seat like
the login screen, as root:

```console
$ derisk setup [--force] [--dry-run] [--size WxH]
$ derisk installer [--size WxH] -- <backend command...>
```

`derisk setup --dry-run --force` walks through its pages without saving.

derisk draws the installer's pages and joins networks. The disk work is done by
the command after `--`, which speaks JSON lines
(`crates/derisk-install/src/install.rs` in derisk). It says hello with the
system's name and source, lists disks, installs one with its steps and output,
and reboots. Where the backend says it can, the Disk page takes several disks
for one system.

Both share the Network page: wired ports and Wi-Fi through NetworkManager, with
`nmcli` (`crates/derisk-install/src/network.rs`). Setup saves a network it joins.
The live installer keeps it only until it reboots.

A page's words are beside a picture that changes from page to page, and during
the installation it follows the work. The pictures come in six looks
(`crates/derisk-scene`), and `DERISK_LOOK` chooses one by its name on any day:
`open-water` (the default), `upriver`, `taken-apart`, `one-day`, `redacted` and
`fish-ladder`. The controls are mcsapi's (`mcsapi-components-gpui`), in colours
that fit each page's ground.

## The Store's catalogue

[The Store](store.md) shows what Flathub's catalogue says, and used to be
empty until the installed system had fetched one. The installer now fetches it
(`src/losos-installer/src/catalogue.rs`), so the Store is full on the first
start, with a network or without. It is a 54 MB download, and takes about
130 MB on the disk. FlatPark's catalogue is not fetched here, so an
unreachable flatpark.org cannot hold the install.

The program that fetches it, `/usr/lib/losos/flathub-seed`, is the new
system's (`nixos/modules/flathub-seed.nix`). The installer mounts the `/usr`
sysupdate has just written and checked, and runs the program with
`systemd-run`, in a root of its own in memory that holds that `/usr`. It
adds Flathub with the key the system pins and has Flatpak fetch the
catalogue, which checks it against that key. Flatpak is not on the medium:
with what it needs it is 700 MB, and the ISO has to stay under the 2 GiB
GitHub allows a release file. repart then copies the files into root as it
makes it, inside the encryption when there is a PIN.

An install does not depend on it. Without a network, when Flathub does not
answer within five minutes, or for a release without the program, the log says
so and the install goes on, and the installed system fetches the catalogue
once it is online. Neither the Windows installer nor an image written
with `dd` fetches one, and [LosOS's layout](#installing-lososs-layout) does
not either.

## Installing onto several disks

The Disk page has a switch on every row, and an install onto several
disks makes one system across them: the system on one, and
[`/home` over all of them](layout.md#more-than-one-disk). The page says
that the system needs all of them to start, and that everyone's files are
lost if one of them fails.

derisk names the disks in the order they are listed, and the backend decides
which holds the system. That one needs the room the layout asks for, 49 GB.
Of the disks that have it, the backend takes one that is not removable, then
one that does not spin, then the largest. If none of them is large enough, the
install stops before anything is erased and says so. Two 32 GB disks do not
make up for one of 64 GB.

A disk on USB and an SD card count as removable, whatever they say of
themselves. A disk under 16 MiB, such as a card reader's own, has no room for
a partition and is refused. So is one that is not the disk the page listed
under that name, since `/dev/sdb` can be another one by the time the person
goes on. That is checked once more right before the first disk is erased.

The install gets one more step, "Joining the disks", after the download:

1. every other disk is erased with the system disk, at the start, and gets
   one partition labelled after the new ESP's UUID;
2. once the scratch partition is gone, the installer makes root, `/home` and
   swap from `disk.nix`'s definitions, as it does for a
   [PIN](#asking-for-a-pin-at-startup), with drop-ins from
   `src/losos-home-disks` that make `/home` btrfs and leave root a share of
   the system disk to match the disks' total;
3. it mounts `/home` and adds the other partitions to it with
   `btrfs device add`.

A PIN encrypts root, on the system disk. `/home` stays as it is with one
disk: each person's home is encrypted by systemd-homed, with their password.
What is around the homes [is not](layout.md#more-than-one-disk).

In the protocol, the backend's `hello` says `"several_disks": true`, and the
install request names the others in `more`. Each disk it lists has a `seq`,
the kernel's number for it, which tells it from another one that gets its name
later:

```json
{"method": "install", "disk": "/dev/vda", "more": ["/dev/vdb"]}
```

`nixos/tests/installer-boot.nix` lays out three disks this way under BIOS and
checks the `/home` they make, and `nixos/tests/home-disks.nix` starts a system
on two disks and resets it to factory settings.

## Installing without a network

A machine that cannot reach the channel installs from a release disk instead.
That is any filesystem labelled `LOSOS-RELEASE` that holds a release's
`SHA256SUMS`, `SHA256SUMS.gpg` and the `/usr`, verity and UKI files they list,
and its `SHA256SUMS.sig` when the ISO carries the [release
key](provisioning/release-key/README.md). udev mounts it at
`/run/losos/release` whenever it appears, and the installer then serves its
files to sysupdate from 127.0.0.1. sysupdate verifies only what it downloads,
so this makes it check the signature and every hash itself, on the bytes it
writes. The installer also checks the disk first, to say plainly what is wrong
with it: `SHA256SUMS` against the signing key with `gpg`, as `systemd-pull`
does, then every file against its line there, refusing any file not listed. An
ISO that carries the release key also checks that key's signature, which
sysupdate cannot: before it erases anything, and again on the files it hands
sysupdate. [GitHub's attestation](releases.md#what-a-pc-checks) is asked for at
the same two moments. Without a network it has to be on the disk as
`attestation.json`, or the release is refused:

```bash
curl --output attestation.json "https://losos-project.github.io/desktop/updates/attestations/$(sha256sum SHA256SUMS | cut -d ' ' -f 1).json"
```

The release disk is for a VM on a network that re-signs TLS with
its own authority, where the channel's certificate never verifies. With the
disk attached, the installer does not need the network at all. The backend's
`hello` names the disk as `release`, and derisk then skips its Network page.

## Installing LosOS's layout

An OS built with `losos.storage.stateless` on (LosOS's layout: a tmpfs root
and an encrypted `/persist`, see `nixos/modules/storage.nix`) makes an ISO
that installs that layout instead of the image, as LosOS's own installer
does, offline. `nixos/modules/installer-stateless.nix` builds, ahead, the
installed system once for each firmware (UEFI, and legacy BIOS)
and unlock (TPM2 or key file), a disko script for each firmware, and a
manifest naming them and this flake, which the installer's live system keeps
in `/etc/losos-installer/stateless.json`. Being there puts all of it in the
medium's store. With the switch off there is no manifest, and the installer
installs the image as described above.

When the backend finds the manifest, an install of the disk picked runs
through [losos-project/common](https://github.com/losos-project/common)'s
installer core, `losos-install-core`, the same steps in the same order as
LosOS's `losos-ctl install` (`src/losos-installer/src/stateless/`):

1. it writes the disk key to `/etc/keys/persist-keyfile` on the live system,
   2048 random bytes as 4096 hex characters with no newline, because disko
   formats through a shell substitution that drops NUL bytes;
2. it copies the flake and writes `install-target.nix` into it: the drive by
   its `/dev/disk/by-id` name, the firmware, the unlock and the architecture,
   which the installed system reads impurely (`install-target.nix`);
3. it registers the medium's store, links `/dev/losos-install/drive0` to the
   drive (the name the prebuilt disko script was built for) and runs the
   script, which partitions, encrypts and mounts the drive at `/mnt`;
4. where a TPM2 is visible, it seals a token to it with `--tpm2-pcrs=`, no
   PCRs, so an update never locks the machine out; without one the key file
   rides in the initrd, and the installer says that anyone with the disk can
   read it;
5. it binds `/mnt/persist/nix` over `/mnt/nix`, copies the key file into
   `/persist/etc/keys`, and runs `nixos-install --system` with the medium's
   closure for this firmware and unlock, which copies from the medium's own
   store and downloads nothing;
6. it lays the flake at `/persist/etc/nixos` as a git repository with one
   commit, which the installed system rebuilds from (`rebuild.nix`).

The Disk page picks one disk here, because the manifest holds only the script
for one, and offers no choice of unlock: the installer takes the TPM2 where
there is one. Several disks, the choice between TPM2 and key file, and a PIN
at startup (refused on this layout for now) are later changes. The manifest
and the planner already take several disks, and the page offers them once the
manifest has a script for more than one.

## Starting the ISO in virt-manager

virt-manager on Fedora, Arch and others starts a UEFI VM from edk2 with
Microsoft's keys enrolled and Secure Boot on. An ISO that is not signed with
LosOS's key (a release built before the key exists, or a fork's build) is
refused by that firmware before any LosOS code runs:

```
BdsDxe: failed to load Boot0001 "UEFI QEMU DVD-ROM" ...: Access Denied
BdsDxe: No bootable option or device was found.
```

Until releases are signed, start the VM with Secure Boot off. In virt-manager,
open **Customize configuration before install**, then **Overview**, set
**Firmware** to the UEFI entry without `secboot` in its name
(`OVMF_CODE.fd`), and begin the installation. On the XML tab the same choice is
`<os firmware="efi">` with `<feature enabled="no" name="secure-boot"/>` under
`<firmware>`. A VM that already exists needs its NVRAM file deleted after the
change.

A signed ISO starts with Secure Boot on. The first start shows shim's
"Verification failed: (0x1A) Security Violation" until the key is enrolled, as
[Secure Boot](secure-boot.md#enrolling-lososs-key) describes. The
`installer-secure-boot` VM test boots such an ISO under this firmware with the
key already enrolled.

## Asking for a PIN at startup

Without a PIN, root is plain ext4. A person's home is encrypted by
systemd-homed, but `/var` is not, and the machines' disks live in it, so a
stolen PC gives up every machine's disk and the journal. A PC with a TPM 2.0
that starts from UEFI is offered more: the installer's PIN page, after the
disk, has a switch to encrypt the system's data and ask for a PIN at every
start. It is off at first. A legacy BIOS PC, or one without a TPM, is not
offered it, because its boot measures nothing the TPM could unlock
against; the backend's `hello` says `"encryption": true` only where it can.

With the switch on, the PIN goes in the install request, never on a
command line, and the install gets one more step after the download. The
scratch partition is gone by then, so the installer makes root, `/home` and
swap itself, from `disk.nix`'s own definitions plus one drop-in,
`30-root.conf.d/encrypt.conf`, that makes root LUKS2 locked to the TPM, and
swap from the same `losos-swap` the first boot runs. repart can lock a
volume to the TPM but cannot give it a PIN, so its slot is only a step.
`systemd-cryptenroll` adds a recovery key, then a TPM slot that needs the
PIN, then removes repart's. The first boot finds every partition it would
have made already there and leaves them be, and
`systemd-gpt-auto-generator` unlocks root through the TPM, which asks for the
PIN on the boot splash. `boot.initrd.luks.forceLuksSupportInInitrd` puts
dm-crypt in the initrd for that, since no `fileSystems` entry names root.

> [!IMPORTANT]
> The installer shows the recovery key once, with a QR code, and the
> Restart button waits until the switch that says it was kept is on. A
> forgotten PIN with no key is a lost root: `/var`, the machines and
> everything else on it.

The TPM slot is bound to no PCRs. The PIN is what stands between a stolen PC
and root, and the TPM's lockout limits how often it can be guessed. Binding
to PCRs would also refuse a changed boot chain, but the installer's own boot
measures different values from the installed system's, and until the UKIs
are signed there is no signed policy to bind to instead.

`nixos/tests/installer-boot.nix` runs this step against a disk with a
software TPM: the key it prints is a recovery key, neither the PIN nor the
key reaches the log, root holds exactly one TPM slot and it needs the PIN,
the right PIN unlocks root through the TPM, a wrong one or none does not,
and the recovery key opens it as well.

## Updating the installer itself

An ISO keeps the installer it was built with. Each release also publishes the
installer alone to GHCR, as `installer-live:<channel>-<version>-<arch>`, so
that an older stick can run the newest one. The bundle has four files:

- `manifest.json`: the version, channel and architecture, the programs to
  start, and the SHA-256 of the archive;
- `manifest.json.gpg`: CI's signature on the manifest, made with the
  [update key](binary-cache.md#replacing-the-update-key) that signs
  releases;
- `manifest.json.sig`: the same by the
  [release key](provisioning/release-key/README.md);
- `export.nar.zst`: the installer's Nix store paths.

`losos-installer-livepatch check` runs once as the live system starts. If the
channel has a newer installer, it writes the version to
`/run/losos-installer/livepatch-offer.json`, and the backend passes that on in
its `hello` as `livepatch`. derisk shows no page for it yet, so nothing is
updated by itself. As root on tty2, this does it:

```sh
systemctl start losos-installer-livepatch-apply
systemctl restart derisk-installer
```

Nix imports whatever root gives it, so the script does the checking. `check`
and `apply` both ask `gpg` first whether a key in
`/etc/systemd/import-pubring.pgp` signed the manifest, as the installer does
for a release. An ISO that carries the release key asks for that signature
too. Then they ask whether the manifest is for this ISO's channel and
architecture and is newer than the ISO. `apply` downloads the archive only
after that, and imports it only if it has the hash in the manifest. A bundle
without a good signature, which includes those published before manifests were
signed, counts as no update.

The update lives in memory and is gone after a restart. `apply` run by hand in
a checkout of this repository builds the bundle there when the channel has
none, and uses it unsigned. `losos.installer.livepatch=0` on the kernel command
line, which Limine's menu can only change on a legacy BIOS, turns both off.
`nixos/tests/installer-live.nix` checks what the script takes and what it
refuses.

## Reporting a failed install

When an install fails, the button on the failed page is "Report the
problem". The report opens as an issue in the project's own repository on
GitHub, `losos.report.repository`, which is the repository the releases come
from unless it is set. The backend writes the report from what it saw:

- the step the install stopped at and the error it stopped with;
- the tools' output during the install, the last 300 lines without the
  download's progress lines;
- the warnings and errors in this boot's journal;
- the ISO's version and architecture, the firmware type, the machine's make
  and model, its CPU, memory and kernel, and the disk it was installing onto.

The page shows the whole text before anything is sent, and the person can
add a note of their own above it. The report is public, so passwords, keys and
cookies that a program logged, MAC, IP and e-mail addresses, Tor and I2P names
and long runs of hex are replaced before it is shown. Only loopback addresses stay,
because the installer's own mirror runs on 127.0.0.1.

GitHub lets only a signed-in account open an issue. A token baked into the
ISO would belong to everyone who downloads it, so the person signs in with
GitHub's device flow instead. "Send" asks GitHub for an eight-letter code,
and the page shows it beside a QR code for `github.com/login/device`. The
person approves it on a phone or another computer, and the backend files the
issue as soon as GitHub hands it a token. The token belongs to a GitHub App
whose only permission is issues. It stays in the backend's memory for that
one report and is never written to disk. The page then shows the issue's
address and its QR code.

The desktop reports its own problems the same way, as
[Reporting a problem](reporting.md) describes.

The same failure on many machines should be one issue. A report's title ends
with a fingerprint of its step and error message, with numbers and device
names taken out, so `/dev/nvme0n1p2` and `/dev/sda2` match. When an open
issue already carries that fingerprint, the report is added to it as a
comment instead.

The ISO offers a report only when it knows the App's client ID, which is
`losos.report.clientId`. The flake sets it from the `LOSOS_REPORT_CLIENT_ID`
repository variable in CI, and a build without it offers no report. The
client ID is not a secret, because GitHub shows it on the sign-in page. To
set it up, register a GitHub App with "Enable Device Flow" checked, no
webhook, and only the "Issues: Read and write" repository permission. Install
the App on the repository, then put its client ID in the variable.
