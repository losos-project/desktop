# The LosOS Flatpak remote

LosOS has a Flatpak remote of its own. It carries three things:

- **The runtimes of Flathub's apps, hardened.** Flatpak apps can run directly
  on the system, with no machine around them, so the runtime is part of what
  protects the system from an app.
- **derisk**, its apps and the whole desktop, so they can be updated without a
  new image and used on other distributions.
- **[Danube](danube.md#the-flatpak)**, the browser, built every day against the
  newest WebKit.

## The hardened runtimes

`nixos/pkgs/flatpak/mirror-script.nix` takes a runtime from Flathub, checks
Flathub's signature, and adds `nixos/pkgs/flatpak/runtime.nix`:

- `libhardened_malloc.so`, GrapheneOS's allocator, and an `LD_PRELOAD` for it
  in the runtime's environment, so each program an app starts uses it. Common
  mistakes with memory, such as using it after freeing it or writing past its
  end, then stop the app instead of letting an attacker take it over.
- `libno_jit.so`, in the same `LD_PRELOAD`. It tells engines that would stop
  [without a just-in-time compiler](jit.md) to do without.
- Slop Sans, the interface font of derisk and its apps, and Inter for a theme
  that names it.
- Kvantum's style plugin, in the KDE runtimes, which draws their apps in
  [derisk's theme](themes.md#apps-of-other-toolkits). Flathub built it, as an
  extension that nothing installs.
- Links to QEMU, swtpm and dnsmasq, in the freedesktop runtime. The
  programs are an extension, `org.losos.Platform.Machines`, because they take
  1.9 GB: `flatpak install losos org.losos.Platform.Machines`.

It changes no file of Flathub's, and the script fails if it would.

These are published, which 93% of the apps on Flathub and FlatPark use:

| Runtime | Branches |
| --- | --- |
| `org.freedesktop.Platform` | 26.08, 25.08 |
| `org.gnome.Platform` | 51, 50, 49 |
| `org.kde.Platform` | 6.12, 6.11, 6.10, 5.15-25.08 |

Flatpak looks for a runtime's extensions in the remote the runtime came from,
so the graphics drivers, codecs and Intel's video driver are there too, as
Flathub built them.

Not protected, or only in part:

- Apps on other runtimes, most of them out of support.
- 32-bit programs, such as part of Steam, and programs without shared
  libraries. Nothing can be preloaded into the second, and the allocator is a
  64-bit library.
- Apps with an allocator of their own, such as Firefox and Chromium. Their
  libraries still use the hardened one.

### Which app gets them

A runtime keeps Flathub's ID. Flatpak takes the runtime an app needs from the
remote with the highest priority that has it, and LosOS has priority 2,
Flathub 1 and FlatPark 0. So an app from any of them gets the hardened runtime
without knowing. If the LosOS remote does not answer, Flatpak takes Flathub's.
`flatpak-losos-runtimes.service` replaces that one later, and also the ones
installed before the system had this remote. It runs at each start and after
each change to the installed apps, and adds the translations and NVIDIA's
driver from Flathub.

### Nobody can remove them

An administrator installs and removes apps without a password, and so does any
program they run. derisk's apps, [the LosOS app](losos-boxes.md#the-losos-app)
and the runtimes in the table are part of the system, so other rules hold for
them (`nixos/modules/flatpak-losos-rules.nix`):

| | The apps | The runtimes |
| --- | --- | --- |
| Remove | Refused | Refused |
| Take from another remote | Refused | An administrator's password |
| Install or update from their own remote | Nobody is asked | Nobody is asked |
| Change or remove that remote, or its key | Refused | Refused |

Flatpak's helper runs as root and takes only the version the remote lists now,
with a valid signature, so nobody can go back to an older one with known holes.
When an app is removed, Flatpak tells the rules only the name the app gives
itself, so LosOS's patch adds the real one.
Once a day, `flatpak-losos-clean.service` removes the runtimes that no app uses.

While the LosOS remote does not answer, an app whose runtime is not installed
yet needs the password, as Flatpak would take Flathub's.

Apps from the Store can be removed as before. All of this is about the system's
copies: a program that runs without a sandbox can install apps for its own user,
as it can change that user's other files.

### Every app is checked

`.github/workflows/flatpak-catalogue.yml` checks every app of Flathub and
FlatPark, over 4,000, against the allocator twice a week, and whenever the
allocator changes. It installs each app and reads its programs and libraries
without running them (`src/losos-flatpak-check`). It fails if one would stop
working:

- The app exports memory functions of its own under the C library's names, but
  not all of them, so memory from one allocator would be freed by the other.
- The preloaded library would replace a function the app defines itself.
- The app brings a C library older than the allocator needs.

The first one is not theory: the allocator's own C++ operators made Firefox
stop at its start, so `hardened-malloc.nix` builds without them.
`hardened-malloc.c` has what else apps needed: GLib's `free_sized` reaches the
allocator the program uses, glibc's internal names such as `__libc_free`, which
Chromium's code calls, reach the hardened one, and a limit on a program's
address space, which the allocator reserves terabytes of, becomes one on the
memory it can write. Programs that ask the C library for its `free` or
`malloc_usable_size` with `dlsym` get the hardened one, as they would pass it
the hardened one's memory. A library opened with `RTLD_DEEPBIND` is opened
without it, for the same reason. The `flatpak-allocator` check tries both.

The report also counts the apps that are not protected, and why. What only
happens while an app runs is not found this way, but `app-trial` opens the
most popular ones ([Opening apps in CI](app-trial.md)). An app with a fault of
its own that the allocator finds gets an exception in
`nixos/flatpak-exceptions`, and the report counts it as not protected.

`verdicts.json` in the run's artifacts also says which apps ship an engine that
makes machine code ([who may do so](jit.md)).

## derisk

derisk's repository publishes `org.derisk.Shell`, the whole desktop in a
window, and `org.derisk.calculator`, `editor`, `viewer`, `monitor`, `files`,
`settings`, `store`, `machines`, `compatibility`, `terminal` and `agent`.
LosOS installs all of them for the whole system
(`flatpak-losos-install.service`, `nixos/modules/flatpak-losos-apps.nix`) and
updates them at every start and once a day, [as the update channel has
them](#channels). It also removes the apps that Android, Windows and the other
systems had before Compatibility.

The session opens an app from its Flatpak, so a fix to one arrives without a new
image. The image's own copy opens it when that is newer, and when the Flatpak is
missing or ends with an error in its first 5 seconds. That copy also opens the System Monitor, which as
a Flatpak lists the processes of its own sandbox only, and files in folders no
Flatpak sees, such as `/tmp` and `/etc`. The menu shows the image's entries
(`nixos/modules/system-first.nix`), and they open the same way.

Some of them work with the computer's own programs: the terminal opens the
computer's shell, Settings calls `systemctl`. They may talk to
`org.freedesktop.Flatpak`, which gives them as much access as a program
without a sandbox. The file manager, the editor and others see all your files.
LosOS takes both from every other app, and
`nixos/modules/flatpak-losos-permissions.nix` leaves them to these.

- `org.derisk.Shell` leaves locking the screen to the desktop around it, and
  apps that only know X11 open outside its window.
- LosOS starts its session, lock screen, login screen, portal and display manager
  from `org.derisk.Shell` too, [outside the sandbox](derisk-from-flatpak.md).

## Danube

`org.losos.Danube` is installed and updated with derisk's apps, and nobody can
remove it either. Every channel has the same one, because a slow channel must not
delay a browser's security updates. Flatpak's sandbox holds it as it holds other
apps, and [nothing of derisk's rights](danube.md#sandbox-and-hardening) is its.

## Channels

There is a remote for each [update channel](releases.md#choosing-a-cadence):

| Remote | derisk's Flatpaks |
| --- | --- |
| `…/flatpak/nightly/` | Of derisk's newest nightly release |
| `…/flatpak/weekly/` | Of its newest weekly release |
| `…/flatpak/monthly/` | Of its newest monthly release |
| `…/flatpak/yearly/` | Of its newest yearly release |

The hardened runtimes and Danube are the same in all of them and are made anew
every day, so that a slow channel does not delay their security updates.

On LosOS, the remote `losos` is the one of the channel chosen in Settings ›
System (`nixos/modules/flatpak-losos-remote.nix`). When you choose a faster one,
derisk's apps become that channel's at once. An app that the channel does not
have yet stays as it is.

## On other distributions

```sh
curl -O https://raw.githubusercontent.com/losos-project/desktop/main/nixos/modules/losos-gpgkey.asc
flatpak remote-add --user --no-use-for-deps --gpg-import=losos-gpgkey.asc \
  --signature-lookaside=https://losos-project.github.io/desktop/flatpak/signatures \
  losos oci+https://losos-project.github.io/desktop/flatpak/weekly/
flatpak install --user losos org.derisk.Shell
```

Any of the [channels](#channels) can stand in place of `weekly`.

With `--no-use-for-deps`, apps keep Flathub's runtimes. To use the hardened
ones, leave it out and add `--prio=2`. derisk's apps bring the allocator with
them and are protected on either.

## How it is published

The images are OCI images on GHCR: this repository's `flatpak.yml` uploads the
runtimes to `losos-project/desktop/flatpak`, every day if Flathub has
updated them, and `danube.yml` Danube, every day if something in it has
changed. derisk's nightly releases on GitHub hold its Flatpaks, and its
slower releases copy them. After a release, derisk's `release.yml` signs those
files and uploads them to `losos-project/derisk/flatpak`, with the channel in
front of the image's tag. A pull request builds the images and uploads nothing.

Flatpak needs a list of the images, and looks for their signatures outside
the registry. Both are files on this site, under `flatpak/`, with a list for
each channel (`website/flatpak-index.js`). `flatpak-index.yml` compares them with GHCR every
30 minutes and publishes the site again when an image is new.

CI signs the digest of each image with a GPG key that only the `flatpak`
environment of the two repositories has, and only `main` may use. The public
key is `nixos/modules/losos-gpgkey.asc`, with the fingerprint
`DC5FA028672A854EE6CEC513FEE76FB17C739C8E`. Flatpak refuses an image without a
signature by it. The key never enters a Nix build.

A signature names the image with the host that has it, `ghcr.io`. When a person
installs an app, a service of Flatpak that runs as root checks the signature,
and it looked for the host of the list instead, so it refused every image of
ours. `nixos/patches/flatpak-oci-registry.patch` makes it take the host that the
list names, as Flatpak does everywhere else. The VM test `flatpak-registry`
installs an image whose list is on another host, and one signed for the wrong
host, which stays refused.

## Try it

```sh
nix build --impure .#losos-flatpak-mirror
result/bin/losos-flatpak-mirror ./repo org.freedesktop.Platform 26.08
flatpak install --user ./repo org.freedesktop.Platform//26.08

cargo run -p losos-flatpak-check -- look libhardened_malloc.so \
  ~/.local/share/flatpak/app/org.mozilla.firefox
```
