# Where the OS lives

The biggest structural change from the pm tree is where the operating system
lives.

In the pm tree the OS was the root partition, `/usr` and `/etc` together,
which sysupdate replaced as a whole, with `/home` beside it. Here the OS is
the Nix store, on its own `/usr` partition, protected by dm-verity. The root
partition holds only state, which is `/etc`'s writable layer, `/var` and the
journal.

```
BIOS boot    Limine's BIOS stage (x86_64)            image
ESP          Limine, its menu, the UKIs              image
usr-verity A dm-verity hash tree for slot A          image
usr A        the Nix store, erofs with Zstandard     image, grown on first boot
usr-verity B                                         first boot, label _empty
usr B        where the next update is written        first boot, label _empty
root         state only                              first boot, FactoryReset=yes
home         homed's LUKS images                     first boot, FactoryReset=yes
swap         RAM-sized, a new key each boot          first boot (losos-swap), if it fits
```

The ISO's installer makes both `/usr` slots ahead of the first boot, and mostly
root, `/home` and swap too, from the same definitions
([Installer](installer.md)).

![The disk from left to right: BIOS boot, ESP, usr-verity A and usr A come from the image; usr-verity B, usr B, root, home and swap are created on the first boot. The UKI's usrhash= names slot A's verity tree, sysupdate writes whichever slot is not in use, and a factory reset empties root and home](images/layout.svg)

> [!IMPORTANT]
> `/usr` is compressed with Zstandard. Each slot is `losos.usrSize` (16G) once
> the first boot has grown it and can never grow again, so every later
> release's store has to fit in it, and a release build fails when it does
> not. Uncompressed, the store had reached 11.7G by October 2026, 7.3G
> compressed; with LZ4HC it was 8.2G, and installs stopped at 97%. The 8G
> the slots shipped with passed in early November 2026 (8.2G compressed),
> which is why they now hold 16G, with 256M verity partitions to match.

Limine's boot code is also in the MBR, so a PC without UEFI starts
the same disk through the same [boot loader](boot-loaders.md).

Swap's key is random and nobody keeps it, so it is new every boot and nothing
swapped out survives a power cut. That is also one reason nothing
[hibernates](hibernation.md).

The disk has to hold both slots, 8G for root and 4G for `/home`, about 45 GiB
in all, and the installer refuses a smaller one before it writes anything.
Swap comes on top of that. A disk with no room for all of it, such as a 64 GB
one in a PC with 16 GB of RAM, gets no swap partition, and starts without
waiting for one.

Swap comes from the disk the system started from, as root and `/home` do.
Every LosOS disk has a partition labelled `losos-swap`, so with two in one PC
the label alone could name the other disk's. A udev rule in `swap.nix` links
`/dev/disk/by-loader/swap` to the one beside the mounted root, and that link
is what `crypttab` opens.

## More than one disk

The [installer](installer.md#installing-onto-several-disks) can put one
system on several disks. One of them, the system disk, holds everything
above. Each of the others holds a single partition, and `/home` is one btrfs
across them all. Only `/home` grows this way: the boot loader, the `/usr`
slots and root have to be on one disk, because `systemd-gpt-auto-generator`
looks for root and `/home` on the disk the PC started from, and sysupdate
keeps both slots beside each other. So one disk still needs the 45 GiB, and
the others can be any size.

```
system disk   the layout above, with /home as btrfs, labelled losos-home+N
each other    losos-home-<start of the system ESP's UUID>, the rest of /home
```

The label ties a disk to its system, so two LosOS systems in one PC never
take each other's. `N` is how many other disks there are. Nothing is
mirrored: if one disk fails, everyone's files are lost. Root is on the system
disk, so the system itself and its journal are still there.

### When a disk is missing

udev holds `/home`'s device back until every disk of it is there, and nothing
mounts it without one: a `/home` written to on fewer disks would no longer
match the disk that comes back. What that means at a start:

- **Late.** The initrd waits up to 30 seconds for as many disks as the label
  names, and the system then 90 more for `/home`. A USB or hard disk that
  shows up in that time is taken, and the start goes on.
- **Missing or dead.** After that the start stops in emergency mode. The
  screen says how many disks `/home` has, and lists the size and model of
  those that can be found, so the missing one is the one not listed. No login
  screen comes up and, as root is locked, no shell. Connecting the disk and
  pressing Enter goes on with the start; so does turning the PC off and on.
- **Back at a later start.** Nothing was written to the others meanwhile, so
  `/home` is as it was.
- **Broken for good.** Only installing again helps. A factory reset is asked
  for in Settings, which a system that stops this early never gets to.
- **Missing at a factory reset.** After its 30 seconds the reset makes `/home`
  on the disks it has. The label keeps its `N`, so the missing disk is added at
  the first start it is back for, and what was on it is erased, as the reset
  would have done. Until then every start waits those 30 seconds for it.

![The text screen a start stops at: A DISK IS MISSING, everyone's files are spread over 3 disks and only 2 can be found, with the two listed and what to do](images/disk-missing.png)

`nixos/tests/home-disks-missing.nix` takes a disk away, plugs it back in and
resets without it.

### A factory reset

`src/losos-home-disks` puts this back after a factory reset, which makes
`/home` again from a definition that knows of one disk. In the initrd,
`losos-home-disks layout` finds the disks with this system's label and tells
repart to make a btrfs, and `losos-home-disks join` adds them to it once
`/home` is mounted (`nixos/modules/home-disks.nix`). On a system with one
disk, both do nothing and `/home` is as before.

Neither changes anything on an ordinary start, and nor does repart: it finds
every partition of `disk.nix` there by its type, and pays no heed to a label,
format or weight that differs. The disks can be moved to another PC, or change
their order in this one, because everything goes by labels and UUIDs. The disk
is full, so a later release must not give a partition a larger `SizeMinBytes=`
or add one without `Priority=`: repart then fails on every disk made before
it, changes nothing, and the update is never counted good.

A release from before 24 December 2026 does not know about several disks. It
still starts such a system and mounts its `/home`, but
`systemd-growfs@home.service` fails there, so an update to one is not counted
good. A factory reset in it makes `/home` ext4 on the system disk alone, with
the label of a system of one disk, and the other disks then stay unused until
LosOS is installed again.

> [!WARNING]
> Do not start a PC with a disk and an exact copy of it (`dd`) both
> connected, or with two disks the same disk image was written to. They have
> the same UUIDs, so either can be the one that is used, and a factory reset
> can erase both.

Anyone who has seen the ESP's UUID can label a disk of their own like that.
So no more disks are taken than `/home`'s label counts: a `/home` that has
all of its disks gets no other, and if too many claim to belong to it when a
factory reset makes it again, it takes none of them and the journal says so.
It takes its own at the first start without the others.

Two gaps are left. While one of the system's own disks is away, a disk
someone labelled fits the count: it is erased and takes the place, at a
factory reset or at the first start after one, and the real disk cannot join
any more. And the UUID is no secret on a disk the raw image was written to,
where it is the same as in the image. The installer gives each system its own.

Only a system that has no `/home` yet has no count to go by, on its first
boot or after a reset the power went out on. It takes every disk with its
label, and does not wait for one that is slow. If that one is missed, the
count is too low from then on, and getting all of them back takes a new
install.

`/home` itself is not encrypted, on one disk or on several, and a
[PIN](installer.md#asking-for-a-pin-at-startup) covers root only. Someone who
takes one of the disks can read the names of the accounts, the size of each
home and when it last changed, but not what is in it.

A factory reset does not overwrite the disks. It tells them to discard what
they held, which most solid-state disks do and hard disks do not, and on
those the old homes stay readable as the encrypted images they were. A disk
that is not there during the reset is not touched at all.

## What this fixes

This layout fixes two things the pm tree listed as limits:

- **`/usr` really is immutable.** The pm tree's boot documentation named
  `systemd-veritysetup` in the boot chain but never built a verity partition.
  Here the root hash is `usrhash=` on the UKI's command line, so a changed
  block in `/usr` fails verification, and a different `/usr` needs a
  different UKI.
- **A factory reset resets the whole machine.** The pm tree's factory-reset
  notes explained that marking only `/home` left `/etc` and `/var` behind,
  and that the fix was to move state off the partition the OS lives on. This
  layout does that, so root is marked too, and a reset returns the machine to
  exactly what the image contained.
