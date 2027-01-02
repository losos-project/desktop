# What needs elevated privileges

Most of LosOS runs as you, and what doesn't is on this page: the actions that
ask for a password, the ones an administrator gets without being asked, and the
services and programs that run as root.

polkit makes these decisions. An administrator is a member of `wheel`, as the
account [Setup](first-boot.md) makes is. The dialog names that person, not
root: administrators here are homed records, not `/etc/group`, so a rule in
`nixos/modules/system-control.nix` asks them as themselves. Everyone else can
still do anything that asks for an administrator, by having one type their
password in [the dialog](sign-in.md#polkit-and-losos-system).

## What asks for a password

| Action | Where | How it runs |
| --- | --- | --- |
| Change the [update cadence](releases.md#choosing-a-cadence) | Settings › System | `losos-system start losos-update-channel@…` |
| Enroll the [Secure Boot](secure-boot.md) key, or take that back | Settings › System | `losos-system start losos-secure-boot-enroll` or `-cancel` |
| Reserve the graphics card for the [gaming machine](gaming-machine.md) | Terminal | `losos-system start losos-gaming-reserve@…` |
| Add a [network share](files-machine.md#network-shares), while the machine for them is off | `losos-shares add` | `losos-system start losos-shares-wanted` |
| Open one of [the PC's own drives](files-machine.md#the-pcs-own-drives) | Files, `losos-files open` | `losos-system start losos-files-drive@…` |
| Turn on signing in with [the eID](tokens.md) for the first time | `losos-eid-signin` | `losos-system start losos-eid-fetch` |
| Start, stop, restart or reload any other system unit, [with a few exceptions](system-control.md) | Terminal | `losos-system <verb> <unit>` |
| Install an update now | Terminal | `losos-system update` |
| Add or remove a [block list, an exception or a DNS server](adblock.md#lists) of your own | `losos-adblock list\|allow\|server` | `losos-admin-call`, which asks every time |
| Set or turn off the [VPN](vpn.md) | `losos-vpn set\|off` | `losos-admin-call`, which asks every time |
| Choose or turn off the [edge](network-machine.md#through-an-edge) | `losos-edge set\|off` | `losos-admin-call`, which asks every time |
| Reset the computer | Settings › System | `systemctl start factory-reset.target`, which asks every time |
| [Join a company](company.md), or leave it | `losos-login-bridge join\|leave` | its own service, which asks every time |
| Add or change [someone else's account](users.md) | Settings › Users | `losos-admin-call`, which asks every time |
| Remove someone's account | Settings › Users | `homectl` |
| Sign someone else out | Settings › Users | `loginctl` |
| Enroll a fingerprint | Settings › Sign-in | fprintd, which asks for your own password |
| Change the computer's name, time zone or language | Terminal | `hostnamectl`, `timedatectl`, `localectl` |
| Manage the system's [machines](hypervisor.md) as a standard user | Machines, `losos-machine` | `org.losos.Machines` |
| Give a machine a disk, a file, a folder, a network or a device of the computer | Machines, `losos-machine` | `org.losos.Machines`, which asks every time |

Settings asks for each of these. In a terminal window, an answer counts for a
few minutes for the same action in that window, except where the table says it
asks every time.

## What an administrator isn't asked for

- Making, starting, stopping and removing [machines](hypervisor.md), as long as
  a machine gets nothing of the computer's.
- Installing, updating and removing Flatpak apps for everyone.
- Setting up printers.

Whoever is signed in at the screen can, without being asked, restart or shut
down the computer, restart into the firmware's settings, use security keys and
smart cards, pause background work with their own
[focus mode](focus-mode.md), turn [schizo mode](schizo-mode.md) or [Tor for the
Store](store.md#through-tor) on or off, and change
[encrypted DNS](adblock.md). Members of `networkmanager`, which Setup
and Settings put new accounts in, can change networks, but not the computer's
name or NetworkManager's own settings. Everyone can change their own account's
name, password and security keys.

## What is refused

polkit refuses `systemctl start`, `stop`, `restart`, `reload`, `enable` and
`daemon-reload` on the system, and `systemd-run` and `run0`, to everyone except
root and the `losos-system` service. An administrator is refused too, without
being asked for a password: the error is "Access denied". The exceptions are
the factory reset and focus mode. [System control](system-control.md) says why,
and what to use instead.

These are refused the same way, because each would run an administrator's own
code as root or write root's files. Root itself is never asked.

- `pkexec`. It is in the image for GameMode, which sets the processor's
  governor through it, and it runs nothing but GameMode's own helpers.
- `machinectl`, `importctl` and `portablectl`, and the services behind them.
  System extensions and portable services can be added only from the
  [recovery shell](troubleshooting.md#no-one-can-administer-the-machine).
- udisks changing the system's own disks. A disks app can't format or partition
  an internal disk, turn on swap, build RAID, LVM or btrfs volumes, change
  `fstab`, or take ownership of a drive's files.
  Removable drives still unlock, format and eject as before.
- udisks mounting a drive or a disc image, also with `udisksctl` or a disks app.
  Files and `losos-files` open drives in the
  [files machine](files-machine.md#the-pcs-own-drives) instead.
- homed taking a whole user record: `homectl create`, `homectl adopt` and
  `homectl register`, `homectl update` on anything but your own name, picture,
  shell, language and ways to sign in, and changes to the keys that sign
  records. A record says where a home goes and which groups it is in.
  [`losos-account`](users.md) adds and changes accounts instead.

`systemctl --user` works as anywhere else, because your own units run as you.

## What runs as root

These services need root, or a capability only root starts with. The image's
other services run as accounts of their own, such as the ad blocker, the lender
of security keys, the update source, Enhanced Assistance's speech recognition
and `losos-system` itself.

| Services | Why |
| --- | --- |
| `derisk-display-manager`, `derisk-setup` | start sessions as the person who signs in, and make the first account |
| `losos-derisk`, `losos-derisk-files` | mount [derisk's Flatpak](derisk-from-flatpak.md) where the login screen starts from it, and write down whether it may be used, which [a plugin](lososd-plugins.md#derisk-files) finds out with no capabilities |
| `systemd-sysupdate`, `losos-limine-*`, `losos-boot-order`, `losos-secure-boot-*` | write the system partitions, the boot partition and the firmware's variables |
| `losos-login-health` | reads what the display manager has on the screen, and remembers that it once had something |
| `losos-update-channel@` | writes the system's settings in `/var/lib/losos` |
| `flatpak-flathub`, `flatpak-flatpark`, `flatpak-flathub-catalogue`, `flatpak-flatpark-catalogue` | write Flatpak's remotes and each hub's catalogue in `/var/lib/flatpak`, the catalogue units with no capability but to clear away the Store's broken downloads there |
| `flatpak-losos`, `flatpak-losos-app`, `flatpak-losos-install`, `flatpak-losos-app-install`, `flatpak-losos-runtimes`, `flatpak-losos-clean` | add the LosOS remote and the LosOS app's with this tree's keys, install derisk's Flatpaks and the LosOS app for everyone, replace Flathub's runtimes with the hardened ones, and remove runtimes no app uses, in `/var/lib/flatpak`; NVIDIA's driver is unpacked in a sandbox while it installs, so all but the first two have fewer limits than the catalogue units |
| `losos-hardware*`, `losos-kms`, `losos-power`, `losos-gaming-*`, `losos-passthrough-*` | load drivers, move devices between them and set the processor's power limits |
| `losos-peripherals*`, `losos-files-*`, `losos-shares-*` | hand devices to machines, and mount what the machines share back |
| `losos-service-machine-*`, `losos-system-machines`, `losos-agent-machine*`, `losos-boxes-wake`, `losos-danube-old-machine` | make and start the system's machines, and leave the one Danube was in to its owner |
| `losos-schizo*`, `losos-net-*`, `losos-network-links`, `losos-vpn-*`, `losos-edge-*`, `losos-machine-labels*`, `losos-boxes-dns` | change routes, firewall rules and bridges |
| `losos-vm-call-relay`, `losos-portal-relay` | call the machines from ports only root may use |
| `losos-machine-windows@` | passes a machine's window on as the person whose desktop shows it |
| `losos-agent-machine-tools@` | passes a request of an Agent's machine on as the person whose machine it is |
| `losos-login-bridge*` | make and lock company accounts |
| `losos-focus@`, `losos-fullscreen@` | freezes the system's background work |
| `ollama-way-out` | carries the model server's downloads out of the network it is alone in |
| `losos-security` | reads the firmware's and kernel's settings, with no capabilities |
| `losos-admin-call-*` | run `losos-vpn`, `losos-edge`, `losos-adblock` and `losos-account` for an administrator |

These programs carry root or one of its capabilities whoever starts them:
`mount`, `umount`, `fusermount3`, `newgrp`, `sg`, `unix_chkpwd`, `pkexec` and
`qemu-bridge-helper` run as root, and `newuidmap`, `newgidmap`, `gamemoded` and
`gnome-keyring-daemon` have a capability each.

All of them start through NixOS's wrapper, which first removes the environment
variables that could change what such a program does. One is `OUTPUT_CHARSET`,
with which glibc before 2.45 let whoever started the program become root
(CVE-2026-136270). `checks.setuid-environment` fails when a wrapper passes it
on.

## Adding something that needs root

1. If starting a unit can do it, write a unit that takes at most an instance
   name, and start it with `losos-system start`. Never call `systemctl` for the
   person: polkit refuses it without asking.
2. If it also needs a file or a secret from the person, name the command in
   `losos.adminCalls` (`nixos/modules/admin-call.nix`), with the subcommands
   that need root, and run it with `losos-admin-call call <name>`. It gets the
   caller's arguments and standard input as root, so it has to check both.

`losos-admin-call` lives in `src/losos-admin-call`. Each command has a socket in
`/run/losos-admin-call` and a polkit action, `org.losos.admin-call.<name>`. The
service asks polkit about whoever connected before it reads anything they sent,
and runs only the command and the subcommands the image named. The journal records who asked for
what, without the input, which can hold keys.

The `admin-call` and `boot` VM tests check that these ask for a password rather
than refuse.
