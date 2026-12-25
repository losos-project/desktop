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
take each other's. `N` is how many other disks there are. udev waits for all
of them before `/home` is mounted, and nothing is mirrored: with one gone the
system does not start fully, and if one fails, everyone's files are lost. Root
is on the system disk, so the system itself and its journal are still there.

`src/losos-home-disks` puts this back after a factory reset, which makes
`/home` again from a definition that knows of one disk. In the initrd,
`losos-home-disks layout` finds the disks with this system's label and tells
repart to make a btrfs, and `losos-home-disks join` adds them to it once
`/home` is mounted (`nixos/modules/home-disks.nix`). On a system with one
disk, both do nothing and `/home` is as before.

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
