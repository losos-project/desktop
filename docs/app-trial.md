# Opening Flathub's apps in CI

`app-trial.yml` installs the most popular apps from Flathub on a runner and
opens each one as LosOS does: on the hardened runtime, under the patched
Flatpak, with the overrides for all apps and through `losos-app-machine`. It
finds apps that LosOS breaks. `flatpak-catalogue.yml` checks the
whole catalogue against the allocator without running anything
([the LosOS remote](flatpak-remote.md)).

To open certain apps yourself, start the workflow on `main` by hand and put
their IDs under `apps`. Their new results replace the
old ones in the Store.

## What counts as opening

An app works if it has a window with something drawn in it for twenty seconds
in a row, within a minute of its start. That is all the test sees. It doesn't
click, sign in or open files.

## How the cause is found

Most apps open and are done. For one that doesn't, `tools/app-trial` goes on:

1. It opens the app on stock Flatpak with Flathub's runtime. If the app
   doesn't open there either, the result is "not tested". Such apps may need
   a graphics card, an account or a device that a runner doesn't have.
2. It opens the app as LosOS does once more. If that works, the app is
   reported as working, and as one that wavers.
3. It leaves out one part of LosOS's at a time. The app has its problem with
   each part without which it opens.

| Part | Where it is |
| --- | --- |
| allocator | `nixos/pkgs/flatpak/runtime.nix` |
| system calls | `nixos/patches/flatpak-sandbox.patch`, `nixos/patches/petronell-carnuntum` |
| jit | [the block on machine code of their own](jit.md), `nixos/patches/flatpak-jit.patch` |
| overrides | `nixos/modules/flatpak-sandbox.nix` |
| launcher | `src/losos-app-machine` |

The report on the run's page lists the apps under those causes. The artifacts
have a picture of the screen and the end of the app's output for every
opening. After a crash, they also have the kernel's line about it, with the
address and the library.

## How it runs

One job builds `kit.nix`: both Flatpaks, and Sway to show windows on. It is
cached until something in it changes. The other jobs unpack it into
`/nix/store` and open about ten apps each, three at a time. Every opening has
an empty account and a new session.

The jobs run in a container, and `tools/app-trial/computer` gives it what a
LosOS PC has and apps need: shared mounts, a folder for X11's sockets, the
system bus, `/dev/net/tun` and systemd-resolved's address.

Before the other jobs start, one opens GNOME Calculator. If it doesn't open,
the run stops: the fault is then the computer's, or all of LosOS's Flatpak is
broken. A job in which no app opens, on stock Flatpak either, fails too, and
its results are left out. A job whose apps open only on stock Flatpak is fine,
since a change on main has exactly the broken apps opened again.

The hardened runtimes are made in place, from Flathub's and the same parts as
`losos-flatpak-mirror` adds, so a change to them is tested before it is
published.

The apps are other people's programs. The jobs that run them have no secrets,
a token that can only read, and accounts without `sudo` for the apps.

## Fixing what it finds

A fix belongs in the part that breaks the app. Where one app needs less than
all others can have, it gets a file in `nixos/flatpak-exceptions/flathub/`.
`nixos/pkgs/flatpak/exceptions.nix` says what such a file can do. It can't give
an app your files, the whole of a bus or other system calls.

`app-fixes.yml` has a coding agent propose fixes. Once a day it takes the part
that breaks the most apps and opens one pull request for it, unless one is open
or the same apps were tried before. `app-trial.yml` then opens those apps on the
pull request's branch, and a comment says which ones open now. A person merges
it. [Coding agents in CI](ci-agents.md) says what holds the agent. To stop it,
set the repository variable `APP_FIXES` to `off`.

Opening an app doesn't show that it needs [a just-in-time
compiler](jit.md) later, as an emulator does for its first game. So
`app-fixes.yml` also asks the agent about 20 apps a day
(`tools/app-fixes/jit`): Flathub's emulators, and the apps in which
`flatpak-catalogue.yml` found .NET, Mono, Wine, Deno, Bun or QEMU. The agent
adds an exception for the ones that need it. It asks about the next 20 once you
merged or closed that pull request, and about every app again after 90 days.

When something that apps run under changes on main, `app-trial.yml` opens the
broken apps again. The weekly run opens them too, besides the 100 most popular
ones. So nobody has to try an app by hand after a fix.

## What the Store shows

An app's page says "Works", "Has problems" with the reason, or "Not tested
yet". Lists have the first two as a small mark. A result counts for the
version that was opened: after an update the app is "not tested yet" until the
next run. A run that opens a part of the apps keeps the last results of the
others.

On main, `app-results.yml` publishes the results as the runtime
`org.losos.AppResults` in [the LosOS remote](flatpak-remote.md), with a branch
for each platform: `linux` for these apps, `android` for apps in the Android
VM. `nixos/modules/flatpak-app-results.nix` installs them and looks for new
ones every day. A branch's only file, `apps.json`, has the results of all the
platform's apps, so nobody learns which app someone looks at, and the last
results stay there without a network. Flatpak checks its signature.

```json
{"platform": "linux", "apps": {
  "org.gnome.Calculator": {"version": "50.1", "works": true},
  "org.example.Paint": {"version": "2.0", "works": false, "why": "closes by itself"}
}}
```

An Android app's ID starts with the store that it is from, such as
`fdroid/org.videolan.vlc`.

The jobs that ran the apps could have been taken over by one of them. The job
that signs therefore runs nothing they made. It takes one file from them, and
`losos-flatpak-app-results` refuses it unless it has only the platform, IDs,
versions and one of three reasons, or for an Android app also "doesn't install".

## Trying it

On a computer where you may add accounts, with Nix, as root:

```bash
kit=$(nix build --impure --no-link --print-out-paths --expr \
  'import ./tools/app-trial/kit.nix (builtins.getFlake (toString ./.)).legacyPackages.x86_64-linux')
$(tools/app-trial/build) try "$kit" /srv/app-trial 1 out org.gnome.Calculator
```

It makes accounts named `apptrial0` and up, and empties them for each
opening.

Apps get their network from systemd-resolved and `/dev/net/tun`, as on a
LosOS PC. If one of them doesn't work, app-trial stops at once: Discord, for
example, shows no window without a network.
