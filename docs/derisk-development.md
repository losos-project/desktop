# Working on derisk

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).

## Building

Requires Rust 1.96 (wasmtime's minimum, for the palette plugins) and the system
libraries mcsapi links against, for example on Debian/Ubuntu:

```console
$ sudo apt install libxkbcommon-dev libwayland-dev libegl-dev libgles-dev libinput-dev libudev-dev libgbm-dev libseat-dev libdrm-dev libpam0g-dev
$ cargo build
$ cargo test --workspace
$ cargo losos-rules --clippy --workspace --all-targets
$ cargo losos-rules --clippy --workspace --all-targets --features derisk/host
```

## Nix

`flake.nix` has a dev shell with the Rust toolchain and the Wayland, libinput,
GPU and windowing libraries. With
[nix-direnv](https://github.com/nix-community/nix-direnv), `direnv allow` enters
it on `cd` (see `.envrc`).

```console
$ nix develop                # the dev shell
$ nix build                  # derisk with the host feature and its portal, plus their units and portal files under share/
$ nix build .#derisk-gpui    # the core apps, login, lock screen and installer
$ nix run . -- session --launch derisk-terminal
$ nix flake check            # rustfmt, clippy and tests (default and host)
$ cargo fmt                  # rustfmt
```

mcsapi comes from Cargo.lock, not a flake input: `cargo update -p mcsapi` moves
it for Cargo and Nix alike.

CI pushes these packages from main to
[LosOS Desktop's Nix cache](binary-cache.md), and `flake.nix` names that cache
and its keys, so Nix can download them instead of building them. Nix asks
whether to use it; `--accept-flake-config` says yes.

## Code rules

No source file may pass 200 lines, so a person can read the code without help.
derisk has LosOS's rules for this and the rest: how Rust and TypeScript are
written, what may be in the repository, and what a pull request says. Its
`CLAUDE.md` lists them.

`bun nix/check-code.ts` checks all of them, and is the `code-rules` flake check
and workflow. What was there before is listed in `nix/`, and those lists only
get shorter: after fixing something, run the check that found it with `--update`.

## Crates

The repository is a Cargo workspace with every crate under `crates/` and nothing
but the workspace at the root:

| Crate | What it holds |
| --- | --- |
| `derisk` | The `derisk` binary with all its subcommands, and the shell's crates under one name. |
| `derisk-actions` | Everything the desktop can be asked to do, and the systemd calls, shortcuts, menus and requests that lead to it. |
| `derisk-keyboard` | The on-screen keyboard: layouts, touch and word prediction. |
| `derisk-shell` | The desktop's state, with nothing drawn: windows, the top bar, the overview, the palette, the widgets and the notifications on screen. |
| `derisk-shell-ui` | What the shell paints itself: the wallpaper, the frames, the startup animation, the theme apps are told of. |
| `derisk-ipc` | The agent protocol, its MCP server, and requests carried out by a language model. |
| `derisk-session` | `derisk session`: the shell on mcsapi's compositor. |
| `derisk-services` | What the session asks of the programs around it: machines, searches, GameMode, power profiles, screenshots. |
| `derisk-notifications`, `derisk-screensaver`, `derisk-tray`, `derisk-polkit` | The session's notification server, the screen saver apps ask to keep the screen on, the icons apps put in the tray, and its polkit agent. |
| `derisk-dm` | The display manager, the login screen's compositor, the installer and first-boot setup, and what derisk asks PAM. |
| `derisk-pam`, `derisk-linux` | The only crates `derisk-dm` calls C through: a safe client of Linux-PAM, and the kernel calls std, nix and rustix have no safe function for (`fork`, the virtual terminals). |
| `derisk-geom` | Geometry, snapping and server-side decorations. |
| `derisk-desktop` | `.desktop` entries and app names and icons by app ID. |
| `derisk-install` | The installer's backend protocol, locales and time zones, and the network. |
| `derisk-scene` | The pictures behind the installer's and the setup's pages, in six looks. |
| `derisk-words` | The text of derisk in the person's language, from the files in `locales/` ([Translations](translations.md)). |
| `derisk-pwquality` | libpwquality, which first-boot setup and Settings check a new password with. |
| `derisk-login` | The greetd login protocol, the lock screen's state and the polkit dialog's. |
| `derisk-portal` | `xdg-desktop-portal-derisk`, which also asks for the keyring's and GPG's passwords ([Portal backends](portal-backends.md#derisks-backend)). |
| `derisk-dialogs`, `derisk-gpui-dialogs` | What the portal's dialogs ask and answer, and their windows. |
| `derisk-secret-exchange` | The encryption of a password on its way to the keyring or GPG, as gcr does it. |
| `derisk-machines` | The virtual machines apps run in (labels, states, starting and stopping them, running programs in them) and the Machines app. |
| `derisk-apps`, `derisk-gpui`, `derisk-icons` and one crate per app | [The core apps](derisk-apps.md). |
| `derisk-gpui-kit` | What every GPUI window is made of: the theme, the frame, icons and labels for screen readers. |
| `derisk-gpui-apps`, `derisk-gpui-settings` | The core apps' windows; Settings, the largest, on its own. |
| `derisk-settings`, `derisk-settings-model` | The Settings app without its window, and the settings file every other crate reads. |
| `derisk-wallhaven`, `derisk-decode` | The Wallpaper page's search of Wallhaven, and the process that decodes pictures from the internet. |
| `derisk-branding` | The name, logo, accent and wallpaper of the system, read from its os-release ([Branding](branding.md)). |
| `derisk-accounts`, `derisk-system-settings` | What Settings does outside that file: signing in and the people with an account; updates, backups, the network, Bluetooth and Schizo mode. |
| `derisk-gpui-shell` | What the session draws over the desktop with GPUI: the top bar, the palette, the overview's cards, the dialogs. |
| `derisk-gpui-flows`, `derisk-gpui-wizard` | The login and lock screens, the installer and first-boot setup, and the pages they share. |
| `derisk-terminal` | [The terminal](terminal.md), the `derisk-terminal` binary. |
| `derisk-terminal-clipboard` | smithay-clipboard, which the Terminal copies and pastes with, kept safe to use after the event loop ends. |
| `derisk-terminal-gl` | OpenGL for the Terminal: its window's context, and drawing the rectangles and glyphs it is handed. |
| `derisk-agent`, `derisk-agent-core`, `derisk-agent-preview` | [The Agent](agent.md): the `derisk-agent` binary and its window, what it does without one, and the previews of the apps it builds. |
| `derisk-agent-enhanced-assistance` | Enhanced Assistance's side of the Agent: a local model that sees the desktop, hears the person and acts for them. |
| `derisk-index` | The file index the palette searches files' text in: the `derisk-index` user service and the session's client. |
| `derisk-redact` | Finds passwords, keys, card numbers and other secrets in a screenshot and blacks them out: OCR, patterns and the desktop's own hints. |
| `derisk-faces` | Counts the faces in front of the camera for the privacy display: libfacedetection over low-resolution V4L2 frames, kept in memory. The `derisk-faces` binary is the camera side. |
| `libfacedetection-sys` | libfacedetection, the face detector `derisk-faces` runs, built from its vendored C++. |
| `derisk-sys` | What the derisk apps ask of the system: std on Linux, an in-memory demo system in a browser. |
| `derisk-web` | The derisk core apps in a browser, on derisk-sys's demo system, for showing them off. |
| `derisk-guests` | The Compatibility app: the other systems whose apps run here, their setup and state, and their apps, each opened as a window of its own. |
| `derisk-plugin` | The interfaces of [palette and overview plugins](derisk-plugins.md), and what loads and runs them. |
| `derisk-app-menus` | The menus Qt and GTK apps publish on the session bus, for the top bar, and telling the app what was picked. |
| `derisk-bar` | What the top bar shows, as the session sends it to the GPUI bar. |
| `derisk-calendar` | The [calendar](derisk-session.md#calendar)'s `.ics` files and iCal links: reading, fetching and keeping them, and which events a day has. |
| `derisk-installer`, `derisk-setup` | The installer's and first-boot setup's pages, choices and commands, with nothing drawn. |
| `derisk-report` | A problem report's state and the reporter's protocol. |
| `derisk-enhanced-assistance` | What [Enhanced Assistance](enhanced-assistance.md) draws over the screen. |
| `derisk-motion` | Easing curves, and the timelines of the startup animation and the login screen. |
| `derisk-flatpak` | How flatpak is set up on the computer: its remotes, folders and architecture. |
| `derisk-time`, `derisk-nearest` | A clock with time zones, and conversion between kinds of number. |

No crate may contain unsafe Rust: the workspace's lints forbid it. The
exceptions do nothing but call C, and give the others safe functions for it:
`derisk-pam`, `derisk-linux`, `derisk-pwquality`, `derisk-terminal-gl`,
`derisk-terminal-clipboard` and `libfacedetection-sys`.

Each crate keeps everything it needs in its own directory (its README, LICENSE
and any `data/`), and reaches its siblings only through the workspace's
`[workspace.dependencies]`, so any crate can move to a repository of its own.

The shell's crates are layers, each using only those under it: `derisk-geom`,
`derisk-desktop`, `derisk-install` and `derisk-login`, then `derisk-actions`,
`derisk-keyboard`, `derisk-shell`, and `derisk-shell-ui` and `derisk-ipc` on
top. They build and test without the compositor, and `derisk` re-exports each of
their modules at the path it had before (`derisk::geom`, `derisk::shell`, ...).
The `host` feature adds the crates of a running session, with `derisk-session`
above the others. A bare `cargo build` or `cargo test` at the root covers
`derisk` and the shell's layers; `--workspace` adds the apps, the portal and
GPUI.

## The showcase video

`scripts/showcase.py` records the desktop in a virtual X server: it starts Xvfb,
runs `derisk session`, drives it with xdotool and the agent socket, and encodes
with ffmpeg. It shows Wayland clients and the core apps side by side. It needs
Xvfb, xdotool, ffmpeg, foot, neofetch and htop.

```console
$ cargo build --release --features host
$ PATH=$PWD/target/release:$PATH scripts/showcase.py derisk-showcase.mp4
```

## The browser demo

`derisk-web` runs Settings, Files, the Text Editor, the System Monitor and the
Calculator in a browser tab: the same crates the session links, compiled to
WebAssembly and drawn by GPUI's web backend on a canvas. They read and write
through `derisk-sys`, whose demo system stands in for the machine: a home folder
in the page's memory and a `/proc` with a made-up LosOS session in it. Nothing
leaves the page, and a reload starts it over. On Linux the crate is empty, so
the workspace's native clippy and tests need no web toolchain.

`scripts/build-web.sh` builds the page into `dist/web` (`index.html`,
`derisk_web.js` and `derisk_web_bg.wasm`). Serve it over HTTP; browsers do not
load WebAssembly modules from `file://` pages. It needs the
`wasm32-unknown-unknown` target and `wasm-bindgen-cli` at the version
`Cargo.lock` pins `wasm-bindgen` to:

```console
$ rustup target add wasm32-unknown-unknown
$ cargo install wasm-bindgen-cli --locked --version <the version Cargo.lock pins>
$ scripts/build-web.sh
$ python3 -m http.server -d dist/web
```

## Flatpaks

`packaging/flatpak/` packs derisk's programs as Flatpaks: `org.derisk.Shell`,
the whole desktop in a window of another one, and each app by its own ID. They
are the same builds as outside Flatpak, on Flathub's `org.freedesktop.Platform`,
with the hardened allocator preloaded.

```sh
nix build .#flatpakApps.derisk-calculator
flatpak install --user ./result/repo org.derisk.calculator
```

CI builds them for every pull request and for every nightly release, which holds
them as `derisk-flatpaks-<program>-<version>.tar`. The slower releases copy
those files. `.github/flatpaks` then signs and uploads the ones of the newest
nightly, weekly, monthly and yearly release, without building them again. Each
of the four is a remote of its own.
[The LosOS Flatpak remote](flatpak-remote.md#channels) says where they are
listed and how to install them. The terminal, the Agent, Settings and the
desktop work with the computer's own programs, through `flatpak-spawn --host`,
so they have as much access as a program without a sandbox.

A session opens an app from its Flatpak when that is installed for the whole
system, and its own copy when it is not or does not start. Its own copy also
opens an app that is newer there than the Flatpak, going by
`share/derisk/built`, which has the time of the commit. And it opens the System
Monitor, which lists only its sandbox's processes as a Flatpak, and files in
folders no Flatpak sees, such as `/tmp` and `/etc`.

`/app/system/bin` in `org.derisk.Shell` has the login screen, the session, the
lock screen and the portal backend for an operating system that starts them
outside the sandbox, as [LosOS does](derisk-from-flatpak.md).
`/app/system/glibc` is the version of the C library they need.

## Releases

Every push to `main` that passes CI is published as a GitHub prerelease,
`nightly-<YYYYMMDD>T<HHMM>` after the commit's time in UTC, with the source as
`derisk-<version>.tar.gz`, the Flatpaks and a `SHA256SUMS`. Every day at 02:17
UTC `release.yml` also cuts a `weekly-`, `monthly-` or `yearly-` release from
the newest nightly when that cadence has none yet this ISO week, month or year:
the same commit and files under the cadence's tag. Only a yearly release becomes
GitHub's latest. These are the cadences the OS releases on
([Release cadences](releases.md#release-cadences)), and a tag is the version to
pin derisk at. Each release is named with an adjective and a verb that share a
letter, from Oxford's word lists, and none is edited once published
(`.github/release`).

`lockfiles.yml` moves every lockfile to what its manifest allows each Monday at
03:00 UTC, in one commit pushed straight to the default branch, where CI checks
it as any other push. The mcsapi crates, which come by git, move to their
repositories' newest weekly releases rather than their default branches, and
never backwards.
