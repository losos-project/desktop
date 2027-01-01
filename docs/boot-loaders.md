# Boot loader and boot screen

LosOS boots with [Limine](https://github.com/limine-bootloader/limine) on
every PC. On UEFI it starts from the ESP. On a PC that starts by
legacy BIOS, or by UEFI's Compatibility Support Module with UEFI turned off,
it starts from the MBR. One disk carries both, so the same image, the same
install and the same updates start on either kind of firmware, and both hand
over to the same Plymouth splash.

```
UEFI   firmware -> ESP: Limine -> chainloads the newest UKI -> systemd-stub
BIOS   firmware -> MBR -> BIOS boot partition: Limine
              -> the newest UKI's kernel, initrd and command line
then   the systemd initrd, under Plymouth -> the login screen
```

![UEFI firmware starts Limine from the ESP, which chainloads the UKI; a legacy BIOS starts Limine from the MBR and the BIOS boot partition, which starts the UKI's kernel, initrd and command line from files beside it. Both reach the same systemd initrd and the /usr slot usrhash= names](images/boot-loaders.svg)

Limine has no script language, so the menu is a plain `limine.conf` that
`losos-limine-menu` rewrites from the UKI file names on the disk (see
[The menu](#the-menu)). Under either firmware it lists the same versions, and
the two `/usr` slots and rollback work the same way on both.

## What it looks like

Limine draws its own menu. The `limine.conf` that `losos-limine-menu` writes
asks for:

- the logo, `limine/salmon.png` on the ESP, centred
  (`wallpaper_style: centered`) on the dark ground (`backdrop: 0a0e12`);
- the terminal and interface colours of the same palette, with "LosOS
  Desktop" as the branding line at the top;
- a three-second countdown (`timeout: 3`);
- on a BIOS, the same menu on the serial port (`serial: yes` in
  `/limine.conf`, at 115200 baud).

Each entry is named "LosOS Desktop `<version>`", which is the line in the
menu and the comment under it. A version that used up its tries says so in
that name. Limine's own help line offers the arrow keys, Enter to boot,
`E` to edit an entry, `B` for a blank entry and, on UEFI, `S` for the
firmware's setup. With Secure Boot on it offers neither `E` nor `B`.

UEFI Limine reads `EFI/BOOT/limine.conf` or `EFI/losos/limine.conf`, the
file beside the EFI program it was started from, and those copies do not
set `serial: yes`. On UEFI that option skips the graphical terminal whenever
the firmware has a serial port, which is every QEMU OVMF run and many
servers, and the menu is then text with no logo. BIOS Limine does not
look beside the EFI program. It reads `/limine.conf`, where serial stays
on, and it still draws the graphical menu.

The menu, the splash systemd-stub shows while the kernel loads, and the
Plymouth splash all show the logo: the 🖥️ emoji with a coho salmon in front
of the monitor. `nixos/branding/logo.nix` puts it together at build time from
Noto's drawing of the emoji (`monitor.svg` beside it) and the salmon that
LosOS itself boots behind, cut out of a NOAA Fisheries photo. The salmon
lives in [losos-project/common](https://github.com/losos-project/common)
(`modules/branding/art/`, with its credit), the flake's `common` input. Its
branding module takes the logo as `losos.common.branding.mark` and draws the
still pictures from it, on the dark palette that derisk and LosOS's WebUI
share. LosOS keeps the salmon alone. [Another logo](branding.md) takes its
place in all of them.

- **Limine**'s wallpaper is `limine/salmon.png`, the logo common fits into a
  640x420 box (`art.framed`). The file is still named after the logo's
  salmon, so that an update replaces the picture on a disk installed before.
- **systemd-stub** shows the UKI's `.splash`, the logo and the name on
  black, centred while the kernel and initrd load. That keeps the screen
  from going dark between the boot loader and Plymouth. `nixos/modules/splash.nix` sets
  it up.
- **Plymouth**, scripted in `nixos/branding/splash.script`, shows the logo
  in the middle of the screen, its salmon swimming in front of its monitor,
  with "LosOS Desktop is starting" under it and a line that grows as the boot
  goes on. The swim is 16 frames drawn at build time from the same salmon. A wave runs from head to tail,
  one stroke a second, and the fish rises and sinks a little. A password
  prompt or a question takes the caption's place. At shutdown the caption
  says "is restarting" or "is shutting down". Plymouth runs from the initrd
  until the login screen takes the display. Nothing on it appears abruptly.
  The screen fades in from the dark ground when Plymouth starts, the caption
  and a prompt cross-fade, and just before the login screen everything fades
  back to the ground except the line, which fills and stays. The login screen
  starts from that frame. It draws the same line in the same place and closes
  it into a dot that opens the screen, as the launch film shows. Esc shows
  the boot log.

![Plymouth while the system starts: the salmon swimming in front of the monitor, "LosOS Desktop is starting" and the progress line in the accent colour under it](images/boot-splash.png)

The start has a sound too, the launch film's closing three seconds, which
are the two bars under its end card, in `nixos/branding/end-track.flac`. It
plays as soon as the kernel finds a sound card, while Plymouth still shows
the logo. At shutdown or restart it plays backwards, after the sessions
and the login screen have closed, under Plymouth's "is shutting down"
screen. `nixos/modules/boot-sound.nix` does this. No PipeWire runs at either
moment, so the sound goes straight to ALSA's default card at whatever volume
the machine was left at. A machine without a sound card plays nothing.

> [!TIP]
> The kernel prints errors only (`loglevel=3`), systemd prints its status
> lines only when a unit fails or the boot stalls (`systemd.show_status=auto`),
> and Plymouth keeps even those behind Esc; every message is still in the
> journal.

The [installer ISO](installer.md) looks the same, but says "LosOS Desktop
installer".

## What is on the disk

```
MBR boot code                       Limine's BIOS boot code (UEFI ignores it)
BIOS boot partition, 1 MiB          Limine's BIOS stage
ESP
  limine-bios.sys                   the rest of Limine for a BIOS
  limine.conf                       the menu a BIOS reads, with serial on
  limine/salmon.png                 the menu's wallpaper
  EFI/BOOT/BOOTX64.EFI              Limine (shim, with Secure Boot's key)
  EFI/BOOT/limine.conf              the menu UEFI reads, without serial
  EFI/losos/grubx64.efi             Limine, where a boot entry can name it
  EFI/losos/limine.conf             the same UEFI menu
  EFI/losos/losos-desktop_<v>_limine.efi  Limine as version <v>'s release signed it
  EFI/losos/installed               what losos-limine-update installed last
  EFI/Linux/losos-desktop_<v>.efi     the UKI, version <v>
  EFI/Linux/losos-desktop_<v>.linux   its kernel
  EFI/Linux/losos-desktop_<v>.initrd  its initrd
  EFI/Linux/losos-desktop_<v>.cmdline its command line (for a BIOS), and schizo mode's
```

Limine's EFI program sits under the name `grub<arch>.efi`, because that is
the file Microsoft-signed shim starts from beside itself (see [Secure
Boot](secure-boot.md)). `nixos/modules/limine.nix` defines the ESP, and
`nixos/modules/limine-efi.nix` adds the SBAT section shim requires.

The image, `system.build.disk` in `image.nix`, and the
[installer ISO](installer.md) run `losos-limine-menu` on the finished disk.
It writes the menu, the wallpaper and, when the disk has a BIOS
boot partition, `limine-bios.sys` and Limine's BIOS boot code, with
`limine bios-install`. The [Windows installer](windows-installer.md) writes
a short `EFI/losos/limine.conf` of its own instead, because it only adds
LosOS beside Windows on a UEFI PC. The BIOS boot partition itself comes from
`nixos/modules/bios.nix`.

UEFI Limine chainloads the UKI, so systemd-stub runs as it would under any
loader. It measures the UKI into the TPM, shows its splash and starts the
kernel with the built-in command line. Limine sets the EFI variables
`LoaderInfo` and `LoaderDevicePartUUID`, as systemd-boot did, and
`systemd-gpt-auto-generator` reads them to find the root disk and mount the
ESP.

BIOS Limine cannot run a UKI, because a UKI is an EFI program. So every
release also carries each UKI's kernel, initrd and command line as
separate files, cut from the finished UKI. sysupdate installs them beside the
UKI as part of the same version, through the transfers in `uki-files.nix`.
A BIOS entry's command line is the UKI's with two changes. systemd
finds the root partition from `LoaderDevicePartUUID`, and a BIOS has no EFI
variables, so `root=gpt-auto` becomes `root=/dev/disk/by-loader/root
losos.esp=<partition UUID of the ESP>`. A udev rule in the initrd links that
path to the partition labelled `root-x86-64` on the same disk as that ESP,
so a second LosOS disk in the machine is never mounted by mistake. The line
also ends in `losos.uki=<the UKI's file name>`. [Boot counting](#boot-counting)
finds this version's UKI by that version's file name, not from the menu
title.
`systemd-gpt-auto-generator` mounts the root disk's ESP at `/boot` only under
UEFI, so a small generator in `bios.nix` mounts it at `/efi` on a BIOS boot.
Nothing here names either: `bootctl --print-esp-path` says where it is.

## Updating the boot loader

The Limine on a disk is the one the image or the installer put there, and
`/usr` carries the Limine its version was built with. After an update,
`losos-limine-update.service` copies the new one over the old, the way
`systemd-boot-update.service` does for systemd-boot. It is defined in
`limine-update.nix`. It runs after `losos-limine-bless`, so a version's boot loader
reaches the disk only after that version has started cleanly. It never goes
backwards: a rollback to an older version keeps the newer boot loader. It
writes each file beside the old one and renames it into place.
`EFI/losos/installed` records which version it installed last, so a boot
with nothing new writes nothing.

It always writes `EFI/losos/grub<arch>.efi`. `EFI/BOOT/BOOT<ARCH>.EFI` and
`EFI/systemd/systemd-boot<arch>.efi` are replaced only when they already
hold LosOS's Limine, the GRUB an older install still starts, LosOS's
systemd-boot, or shim with one of those beside it. So on a disk the
[Windows installer](windows-installer.md) set up, `EFI/BOOT/BOOT<ARCH>.EFI`
stays Windows'. A `grubenv` left from GRUB is removed. It then
rewrites the menu with `losos-limine-menu`. When the disk has a
BIOS boot partition, it also rewrites `limine-bios.sys` and Limine's BIOS
boot code. Any file it adds to a disk the Windows installer set up goes on
that installer's list, so uninstalling LosOS from Windows removes it as
well.

NixOS's own boot loader modules stay off (`boot.nix`), because this OS is
never rebuilt in place.

UEFI used to boot with systemd-boot and then with GRUB. A disk installed
before the switch keeps starting the loader it has until the first boot of a
version with Limine reaches `boot-complete.target`. Then
`losos-limine-update` puts Limine at every path that loader was started from.
While systemd-boot is what started the machine, `losos-limine-bless` and
`losos-limine-trial` leave the boot to systemd-boot's own tools.

## The menu

`losos-limine-menu` (`nixos/modules/limine-menu.sh`,
`limine-menu-entries.sh` and `limine-menu-write.sh`) writes the menu. It runs on the disk when the image
and the installer write it, at every boot and shutdown through
`losos-limine-menu.service`, after a trial or a bless renames a UKI, and
after `losos-limine-update`. It looks for
`EFI/Linux/losos-desktop_*.efi` on the ESP
and, where there is one, the XBOOTLDR partition, and writes one entry for
each UKI:

1. the UKIs with tries left, or with no count at all, newest version first;
   the first entry is the one Limine starts when the countdown ends;
2. after them, any that used up their tries, with "(failed to start)" in
   their comment;
3. on UEFI, Windows Boot Manager when it is on the ESP.

Each UKI gets a UEFI entry, which chainloads it, and, when its
kernel and `.cmdline` file are beside it, a BIOS entry, which starts that
kernel and initrd with the command line described above. `if_fw_type` makes
Limine show only the entries for the firmware it is running on.
`/limine.conf` is the BIOS copy. `EFI/BOOT/limine.conf` and
`EFI/losos/limine.conf` are the UEFI copy. The list of UKIs is the same;
only the serial lines and the picture's hash differ, and Limine shows no
picture without a hash while Secure Boot is on.
An uncounted UKI has an empty try field in
the scan. The fields are separated with `|`, because a tab would drop that
empty field and the entry's path would name the wrong file.

While [schizo mode](schizo-mode.md#the-kernel) is on, each version has two
entries. The first starts the kernel with schizo mode's settings, and the
second, "(standard kernel settings)", without them. On UEFI the first has the
line `cmdline: @1`, which makes systemd-stub take the UKI's second command line.
On a BIOS it has the longer command line itself. The second line of the
version's `.cmdline` file says what both need, so a version without that line
keeps its one entry.

The menu's editor is on (`editor_enabled: yes`). `E` opens the highlighted
entry's lines, `protocol`, `path` and, on a BIOS entry, `cmdline`, and
F10 or Ctrl+X starts the edited entry for that one boot. A UEFI entry has no
command line of its own: it starts the UKI with one that is built into it. With
[Secure Boot](secure-boot.md#while-secure-boot-is-on) on, Limine keeps the
editor off and starts EFI programs only.

## Boot counting

sysupdate installs a UKI with three tries in its name,
`losos-desktop_<v>+3-0.efi`, as `update.nix` sets up. Limine cannot rename a
file or keep a count, so userspace keeps it in the file name:

- `losos-limine-trial.service` spends one try as soon as the ESP can be
  seen. It renames this version's UKI, `+3-0` to `+2-1` and so on, and
  rewrites the menu in the same run. Both are on the disk when it ends, so a
  power cut afterwards still starts the renamed file. A kernel that dies
  before the service runs is started again with the same count.
- `losos-limine-bless.service` is the other half. Like
  `systemd-bless-boot.service`, it is ordered after `boot-complete.target`.
  It renames the version that started to `losos-desktop_<v>.efi`, which
  counts as blessed, and rewrites the menu again.
- `losos-login-health.service` holds `boot-complete.target` back until a
  login screen, or a session, has been on the screen for ten seconds, which
  derisk's display manager records in `/run/derisk-dm/on-screen`. A version
  whose login screen has not appeared after five minutes is not blessed. A PC
  with no display connected passes after 30 seconds, and so does one on
  which no version has shown a login screen yet, after the five minutes. It
  does not restart the PC: each start uses a try, and after the third the
  older version is the default. It cannot see a login screen that runs but
  draws nothing.
- A UKI that runs out of tries keeps the name `losos-desktop_<v>+0-3.efi`,
  the name systemd-boot gives an entry that used up its tries. The menu puts
  it after the others, so the older version is the default again.

![A new UKI arrives with +3-0 in its name, three tries; each start uses one; reaching boot-complete.target blesses it, and running out of tries leaves it as +0-3, after the older version in the menu](images/boot-counting.svg)

The trial and the bless find this version's UKI by its file name, `losos-desktop_<v>.efi` or
`losos-desktop_<v>+*.efi`. The menu's entry title is not that name, so
`LoaderEntrySelected` is not either. `losos.uki=` is still on a BIOS boot's
command line. A `grubenv` from a GRUB disk is not read, and
`losos-limine-update` deletes it.

## The installer ISO

The [installer ISO](installer.md) starts with Limine too, with the same
colours and wallpaper. On UEFI, its appended FAT partition holds Limine as
the removable-media boot path, with the installer's UKI, its kernel and
initrd, and a menu with one entry, **Install LosOS Desktop**, which
chainloads the UKI. On an x86_64 BIOS, Limine's CD boot image starts it from
a disc or a USB stick, and reads a menu of its own whose entry starts the
kernel and initrd from `boot/` on the ISO 9660 filesystem. Plymouth then shows "LosOS
Desktop installer is starting" until the installer takes the screen.
`nixos/installer/iso.nix` builds it.

## Secure Boot

A release signed with LosOS's key starts with Secure Boot on.
Microsoft-signed shim goes in front of Limine on the ESP, Limine and every
UKI are signed, and the key is enrolled once in shim's MokManager. [Secure
Boot](secure-boot.md) has the details, and how to enroll the key. Secure Boot
is UEFI's and does not apply to a BIOS boot.

> [!IMPORTANT]
> An image built without the key, such as a fork's or a local build's, has
> Limine alone on the ESP, unsigned, and starts only with Secure Boot off.

## Tested

`nix flake check` boots the image under UEFI in `checks.x86_64-linux.boot`
and checks that `LoaderInfo` names Limine. The test then renames the UKI to
the name sysupdate gives a new one, reboots, and checks that the file was
blessed. In between it cuts the power right after a try is spent, and the next
start has to work. It also checks that the UEFI menu names `losos-desktop_1.efi` and
does not set `serial: yes`, that `losos-limine-update` replaces an older
boot loader, and that `losos-boot-order` puts LosOS's firmware entry first
again.
`boot-bios` boots the same image under QEMU's SeaBIOS and checks the ESP
mount without EFI variables, the BIOS boot code an update rewrites, boot
counting, and that root still comes from the disk the boot started from when
a second disk carries a root partition labelled as LosOS's.
`installer-boot` and `installer-boot-bios` start the installer ISO under
each firmware, and `installer-secure-boot` starts it with Secure Boot on.
`secure-boot` boots the image the same way ([Secure
Boot](secure-boot.md#tested)). The tests fail if `EFI/losos/grubenv` is
present: Limine does not use it, and a new image does not create it.
