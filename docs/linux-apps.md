# Ubuntu and Fedora app support

App support runs Ubuntu's and Fedora's apps on this desktop, each in a window
of its own. Ubuntu and Fedora are pages of
[Compatibility](android-apps.md#the-first-time), and each is a virtual machine that belongs to the
person who sets it up. You can have one, both or neither.

Use it for an app that comes as a `.deb` or an `.rpm`, or that only `apt` or
`dnf` has. The [Store](store.md)'s Flatpak apps need none of this.

| App | System | Download | Space it needs to set up |
| --- | ------ | -------- | ------------------------ |
| Ubuntu | Ubuntu 26.04 LTS | 404 MB, then about 100 MB of packages | 8 GB |
| Fedora | Fedora 45 | 607 MB, then about 100 MB of packages | 8 GB |

## The first time

**Set up** on Ubuntu's page starts the person's own unit,
`linux-system-setup@ubuntu`, through `ubuntu-app-support setup`. The unit goes
on while no window is open, and keeps the PC awake:

1. It checks that there is room.
2. It downloads the system's own image for virtual machines from its makers,
   and checks it against the checksum in `src/linux-systems/src/image.rs`. A
   download that was cut off goes on where it stopped.
3. It makes the machine's disk of it, in `~/.local/share/ubuntu-app-support`.
   The disk can grow to 64 GB, and takes up what is used.
4. It starts the machine, which installs what an image for servers doesn't
   have: a terminal, fonts, icons, OpenGL and Vulkan. They come from Ubuntu's
   or Fedora's own servers. Then it removes [what nobody uses
   here](#a-slim-system).

It is over when the machine says which apps it has.

## Every time after

An app opens from the app grid, and the machine starts by itself if it is off.
With no app open for five minutes it [falls asleep](guest-sleep.md).
**Stop** shuts it down properly, and so does logging out. **Open terminal**
opens a terminal in the machine, where you are the user `user` and `sudo` asks
for no password.

To install an app, open its `.deb` or `.rpm` in Files ([Packages](packages.md)),
or type it in the terminal:

```sh
sudo apt install gimp      # Ubuntu
sudo dnf install gimp      # Fedora
```

It is in the app grid within half a minute, and can open your files
([Router](router.md)). An app that only runs in a
terminal is not in the grid. Both systems install their own security updates
while they are on. A new version of Ubuntu or Fedora is yours to move to, as
on any PC.

To start over, press **Stop** and remove `~/.local/share/ubuntu-app-support`.
That removes every app and file in the machine.

## A slim system

Ubuntu is Canonical's own [Ubuntu
Minimal](https://documentation.ubuntu.com/public-cloud/en/latest/all-clouds-explanation/ubuntu-base-and-minimal-images/), the
smallest image it makes: half the packages of its image for servers. Fedora's
makers have no smaller one that starts as a machine of its own, so it is Fedora
Cloud. From a new machine, `prepare` removes what a desktop's app never needs:

- in Ubuntu snapd, LXD's installer, crash reports, Ubuntu Pro's client, the SSH
  server and processors' microcode,
- in Fedora Podman with its emulators for other processors, the SSH server, the
  sign-in service for companies (SSSD) and QEMU's guest agent.

`apt` and `dnf` bring any of them back. An app that Ubuntu only has as a snap,
as Firefox is, brings snapd with it when `apt` installs it. Security updates
stay on. What looks after a PC's own hardware in Ubuntu, and Fedora's sign-in
screen and `systemd-homed`, are switched off as well. Ubuntu Minimal would leave
out every app's translations; here apps keep them. A machine that was set up
before this keeps all it has.

## What an app can reach

The app runs in the machine, with a disk of its own. It sees none of your
files, and none of your other apps. It reaches:

- the internet, through [passt](https://passt.top), as your own apps do. It
  can't reach this computer's own services on `127.0.0.1`,
- the screen, for its own windows, as a sandboxed app: the compositor keeps it
  from the screen, the clipboard's history and other apps' windows,
- the sound server for sandboxed apps ([App machines](app-machines.md)), for the
  speakers and the microphone,
- the graphics card, as a virtual one. Switch that off in **Settings >
  Graphics card**,
- LosOS's own programs in `/nix/store`, which it can read and not change. There
  are no secrets in there.

An app can become root in the machine, and so can change every other app in
there. The machine is the boundary, not the app.

## How it works

`linux-systems` (`src/linux-systems`) is the program behind both commands. The
unit `linux-system@ubuntu` (`nixos/modules/linux-systems.nix`) is the machine:
the person's own QEMU, with KVM where the PC has it, half of the PC's memory up
to 8 GB, and half of its processors up to 8. Memory that the machine doesn't
use goes back to the PC.

The machine gets a CD as its second disk, `nixos/pkgs/linux-systems/seed.nix`. The first time,
cloud-init, which both images have, reads from it that it is to make the user
and a unit, `losos-apps`. At every start that unit runs two scripts from the
CD: `prepare` installs what is missing, and `serve` starts `linux-app-server`.
That program is in LosOS's `/nix/store`, so the machine always has the one that
fits this LosOS and nothing in it needs an update of ours.

`linux-app-server` listens on the machine's vsock, a connection that only the
person's own programs have the other end of. It speaks
[app windows' messages](app-windows.md#the-protocol):

- It lists the apps from their desktop entries, with their icons. LosOS writes
  them into the app grid as `ubuntu.<id>.desktop`.
- It starts an app under [waypipe](https://gitlab.freedesktop.org/mstoeckl/waypipe),
  which carries its Wayland windows to this desktop. Nothing is filmed or
  encoded: the compositor here draws them as it does any app's. An app for X11
  gets an `xwayland-satellite` of its own.
- It installs a package it is handed, with `apt-get` or `dnf`, and says why if
  that fails.

An app has a display of its own, from waypipe, and the machine has none. The
desktop portal that GNOME's apps bring is a program of the whole machine, so its
helpers for dialogs can't start. `prepare` tells it to do without them, in
`/etc/xdg-desktop-portal/portals.conf`, and apps open their own dialogs. Without
that, each of GNOME's apps waited over a minute before its window came. The file
is written once, and a change to it stays.

PureDarwin's apps come the same way ([macOS](macos-apps.md#its-apps-windows)),
and both use `src/app-windows/machine`.

`journalctl --user -u linux-system@ubuntu` has what the machine printed as it
started.

## Testing

`nixos/tests/linux-systems.nix` sets Ubuntu up, starts and stops it with
stand-ins for its download, systemd and QEMU, and checks what QEMU is told.
`nixos/tests/packages.nix` opens a `.deb` and an `.rpm` as Files does. Neither
starts a real Ubuntu or Fedora: that takes both downloads, which the tests'
sandbox doesn't allow. [`linux-app-trial.yml`](linux-app-trial.md) does, and
opens a hundred apps in each.
