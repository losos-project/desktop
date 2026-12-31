# The files machine

A USB stick's filesystem is whatever its last owner put on it, and the
kernel's filesystem code is some of its most attacked. On a PC, drives and
SD cards are mounted in sys-files, a machine of their own, and only their
files cross to the host. sys-files has no network card at all, so nothing
on a drive can reach anything but the host.

Like the [network machine](network-machine.md), sys-files is BusyBox, one
program (`losos-filesd`) and the host's own kernel, hidden from the
Machines app.

## How a drive gets there

- A USB drive is moved there by the [peripherals](peripherals.md) router,
  over USB/IP. The router starts sys-files if it is not running.
- An SD card reader on the PCI bus is handed to sys-files at boot, and
  sys-files starts at boot to hold it. A PC without an IOMMU keeps the
  reader, and `losos-files-card@` hands over the card's partitions when a
  card is put in.
- A partition of another disk in the PC, such as a second hard disk or
  another system's, is handed over when somebody [opens it](#the-pcs-own-drives).

`losos-filesd` mounts each filesystem it recognises: FAT, exFAT, NTFS,
ext2 to ext4, Btrfs, XFS, F2FS, and CD and DVD formats. Nothing on a drive
can run, and nothing on it can be a device. It leaves other things alone,
such as swap or an encrypted volume.

## In Files

On the host, `losos-files-host` mounts each volume for the person whose
session is in front, under `/run/media/<user>/<name>`. The folder
`/run/media/<user>` is root's: the person can open it but not change what
is in it, because root mounts there. It uses sshfs, with
OpenSSH's `sftp-server` in the machine at the other end of a
`losos-vm-call` connection. The name is the volume's label. The files show
as the person's own, and the kernel checks access as it would for their
own files. Other accounts cannot open them. No program on a volume can be
started from there; copy it to the home first.

`losos-files eject <name>` unmounts a volume and tells the kernel the drive
is going, so it can be pulled out. `losos-files list` lists what is
mounted.

## The PC's own drives

Files lists the PC's other drives below the ones that are open. Click one to
open it. An administrator has to authenticate, as the drive may hold another
person's files. In a terminal:

```sh
losos-files drives       # the drives that are not open: device, name, type, size
losos-files open sdb1    # opens one, and prints the folder it is at
losos-files eject Data   # closes it again
```

`losos-files open` starts `losos-files-drive@<device>` through
[`losos-system`](system-control.md). The unit plugs the one partition into
sys-files as a USB drive, and `losos-filesd` mounts it like any other. The
host never mounts it, and cannot by accident: the unit holds the partition
open for itself alone until the drive is out of the machine again, with
everything on it that was written. The drive is closed when it is ejected,
when somebody else comes to the screen and when the PC shuts down.

udisks can't mount a drive on the host either. `udisksctl mount` and the mount
button of a disks app are refused with "Not authorized", for administrators
too.

What the PC's own system is on is never offered: its partitions, the EFI
partition, swap, and anything the host has mounted. Neither is a filesystem
that `losos-filesd` doesn't mount, such as an encrypted one.

A drive that can't be opened, because it is damaged for one, is taken out of
sys-files again. Files says why, and still lists it.

A Windows partition that Windows did not shut down properly opens, but can
only be read. This includes a PC that hibernated or that has Windows' fast
startup turned on. Shut Windows down with `shutdown /s /t 0` to write to it.

## Lazy

sys-files powers itself off five minutes after the last drive goes, and
gives its memory back to the host while it runs. The next drive starts it
again.

## Network shares

SMB, NFS and WebDAV shares are mounted in a second machine, sys-shares,
which is sys-files with a network card. That card is on the host's link to
the network machine, which routes it as it routes the host: through the
ad blocker's DNS, and through Tor in schizo mode. sys-shares keeps the
shares and their passwords on a small disk of its own, which only it
reads. The host only remembers that shares were added, so it can start
sys-shares at boot.

```sh
printf '%s\n%s\n' "$user" "$password" | losos-shares add Photos smb://nas/photos
losos-shares list
losos-shares remove Photos
```

In a terminal, `losos-shares add` asks for the share's user and password when
nothing is piped in. Leave the user empty for a guest or NFS share.

Adding a share starts sys-shares through `losos-system`, so while it is off an
administrator has to authenticate. Outside the desktop, on a text console, only
the terminal can ask for that password, so `add` is refused there when the
share's user and password are piped in. Let it ask for them instead.

The shares appear under `/run/media/<user>/<name>` like drives.

[Backups to a LosOS box](backup.md) do not use sys-shares. They talk HTTPS
to the box through the LosOS boxes machine and check the box's
certificate on every connection.

## The pieces

| Piece | Where |
| --- | --- |
| The files machine and its host half | `nixos/modules/files-machine.nix`, `losos-files-host.nix`, `losos-files-host.sh` |
| The network shares machine | `nixos/modules/shares-machine.nix`, `losos-shares.sh` |
| The PC's own drives | `nixos/modules/files-drives.nix`, `src/losos-files` |
| The machines' program | `src/losos-filesd` |
