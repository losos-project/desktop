# LosOS Desktop

LosOS Desktop is a desktop operating system built around the
[derisk](https://github.com/losos-project/derisk) desktop. It installs as an
image, updates with `systemd-sysupdate`, and gives every user an encrypted
`systemd-homed` home. Wherever systemd has a component for a job, LosOS uses it.

The OS is a NixOS configuration: `flake.nix` plus the modules in `nixos/`. It
uses stock glibc packages from nixpkgs `nixos-unstable`, pinned by
`flake.lock`, for `x86_64-linux`. Nix fetches them from
cache.nixos.org, and paths that CI already built come from the project's GHCR
cache ([Binary cache](binary-cache.md)). [`losos-system`](system-control.md)
administers the machine, and [`losos-machine`](hypervisor.md) makes its virtual
machines.

![The derisk overview: the open windows as tiles, workspaces along the top, and the clock, suggested apps, services, calendar and notes beside them](images/overview.png)

[What it looks like](tour.md) has more screenshots.

These pages are on the computer too. Search for **handbook** to open them in
[Danube](danube.md), also without internet. Danube is set up the first time it
starts, which needs the internet once.

## What you get

Apps that the image does not carry come from [Flathub](https://flathub.org),
with [FlatPark](https://flatpark.org) as an alternative, through derisk's
[Store](store.md). They run under
[Flatpak's sandbox with less than they ask for](flatpak-apps.md), which is
[stricter](flatpak-sandbox.md) than Flatpak's own. Only browsers, Java and
Electron have [a just-in-time compiler](jit.md). A file you downloaded opens
[in a container](app-machines.md) that is thrown away after. Apps
[ask you](flatpak-folders.md) before they open one of your folders, and their file dialogs run in
[the portal machine](portal-machine.md). [The LosOS remote](flatpak-remote.md)
has hardened copies of Flathub's runtimes for them, and derisk and its apps as
Flatpaks, which [the desktop itself starts from](derisk-from-flatpak.md) too. A
[package](packages.md) for Windows, Android, iOS, macOS,
Ubuntu or Fedora opens in that system, once you say yes. [Router](router.md)
opens a document in the app that is for it, in whichever of these systems that
app is, and shows you each one's files.

- [Danube](danube.md) is the web browser: WPE WebKit in an mcsapi window.
- [Ad blocking](adblock.md) uses filter lists and covers every app.
- [Schizo mode](schizo-mode.md) sends every connection through a Tor gateway
  machine, like Whonix, and blocks traffic while the gateway is down.
- [`derisk-terminal`](terminal.md) renders on the GPU, or in software without
  one, and uses the Nerd Font build of the theme's monospace font. Its shells
  are in [a container](terminal-container.md), away from your passwords and keys.
- [Phones](phones.md) that run KDE Connect send files to the computer, and one with
  LosOS Connect also shows its state and locks it.
- [LosOS Connect](moving.md) copies your files from your old computer.
- [The Agent](agent.md) runs Claude Code in its own window, with live previews
  of the apps it builds.

The command palette finds files by name and by content, PDFs and office
documents included. It searches an index of your home and any folders you add
on the **Privacy** page of Settings, which `derisk-index.service` keeps up to
date. Turning the index off on that page deletes it. The palette also takes
plain-language requests, and [Ask derisk](assistant.md) answers the ones its
rules don't cover with a small local model through Ollama.

[Enhanced Assistance](enhanced-assistance.md), on Super+Shift+Space, looks at
the screen and does what you ask in the open apps, or shows you where to click.

The system font is [Slop Sans](https://github.com/context-dot-dev/slopsans), the
font of the LosOS web interface. It is made from Inter, and draws a red line
under English phrases that AI text is full of, such as "in today's fast-paced
world". GTK and Qt apps and browsers show all of them; derisk's own apps only
single words, such as "furthermore". Apps that never read derisk's theme use it
too. A theme can pick any installed font, Inter among them. Noto draws the
scripts Slop Sans has no letters for, such as Chinese, Japanese, Arabic and
Hindi, and the emoji (`nixos/modules/fonts.nix`). `checks.x86_64-linux.fonts`
fails when one of the 250 or so languages fontconfig knows is missing a letter.
Chinese characters take the shapes of the language chosen in the setup.

Animations play at full length for your first two hours at the desktop, then
speed up over a few days until they run four times faster. They never
disappear. derisk counts the time in `~/.local/state/derisk/familiarity`.
**Settings › Appearance › Animations** turns this off or restarts the
count, and **Reduce motion** still swaps motion for cross-fades.

## What this repository writes itself

nixpkgs provides the packages. This repository adds:

- `nixos/`, the modules that assemble the OS.
- `src/losos-security`, the OS half of the [security report](security-report.md), on the system bus.
- `src/losos-swap`, which sizes a swap partition to the machine's RAM for `systemd-repart`.
- `src/losos-home-disks`, which keeps `/home` over [several disks](layout.md#more-than-one-disk) through a factory reset.
- `src/losos-installer`, the backend behind `derisk installer` on the
  [installer](installer.md) ISO.
- `proxy/`, the GHCR binary cache and update proxy, which CI also uses.
- `tools/nix-cache-push`, which CI uses to fill that cache.

This repository used to build the OS a second time from about ninety pm
recipes. [What maps to what](from-the-pm-tree.md) says where each piece went.
One thing has no replacement: the recipe tree built everything with cross-DSO
control-flow integrity (CFI) and ThinLTO. nixpkgs enables fortify, the stack
protector, stack clash protection, RELRO, bind-now and zeroed call-used
registers, but no CFI.

[losos](https://codeberg.org/dasmatus/losos) is the headless sibling: an
appliance with no desktop. This repository copies its house style but none of
its technical decisions.

## Where to start

- [derisk](derisk.md), the desktop: its shortcuts, its apps and how it works.
- [Building](building.md) the image, the installer ISO and a release.
- [Everything systemd, and the exceptions](systemd.md).
- [What this trusts from outside](trust.md).
- [What is not done](not-done.md).

LosOS Desktop is licensed AGPL-3.0-or-later.
