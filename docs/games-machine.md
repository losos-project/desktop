# The games machine

The games machine is where the Epic Games Launcher and Heroic Games Launcher
run. It is a [machine](hypervisor.md) of its own, so a game store's login, its
downloads and the games it installs stay out of the host and out of your other
machines. Fortnite Save the World installs here, from either launcher.

`nixos/modules/games-machine.nix` adds it, and `nixos/guest/games.nix` is what
runs in it. It is on x86-64 PCs only. Both launchers, and the Windows games
they run, are built for x86-64.

> [!NOTE]
> Fortnite runs on Linux, in beta, since 2 December 2026, and this machine
> cannot run it. Easy Anti-Cheat Linux v2 checks how the computer booted,
> and this machine boots a NixOS kernel that Epic does not recognise. The
> [Fortnite machine](#the-fortnite-machine) below is the one that can.
> Both install Save the World; only the Fortnite machine launches it.

## The machine

The computer creates the machine at first boot as `games`, framed in orange,
with 8 GiB of memory and a 256 GiB disk, and does not start it. The disk takes
room only as games are written to it. A machine's disk grows once, to its
creation size, and nothing enlarges it later, so the size is chosen for
Fortnite's download, which is over 100 GiB. Remove the machine in the Machines
app and it is not made again.

Its two apps are in the command palette whether the machine runs or not.
Picking one starts the machine, and the app's window opens on the desktop like
any app of a machine.

| App | What it is |
| --- | --- |
| Heroic Games Launcher | nixpkgs' Heroic, free software in the image. It signs in to Epic, GOG and Amazon, and runs Windows games with Wine and Proton. |
| Epic Games Launcher | Epic's own launcher, the Linux preview. It is not in the image. |

## The Epic Games Launcher

Epic's licence lets nobody pass the launcher on, so the image carries only
`losos-epic`. The first time you open it, `losos-epic` downloads Epic's
AppImage into `~/.local/share/losos-epic` in the machine and unpacks it. That
takes about 170 MB. It runs nothing from the download while unpacking, since
an AppImage is a small program with a file system after it.

Every later start asks Epic's download link which build it points at, and
downloads again only when that build is not the one in the machine. Without a
network the copy in the machine stays.

The launcher runs in an FHS environment built for it, with the C library, X11,
the graphics and sound libraries, and the 32-bit half Proton needs. It draws
through the machine's X11, which `xwayland-satellite` serves
([The guest template](hypervisor.md#the-guest-template)). The first time you
install a Windows game, the launcher downloads its own GE-Proton.

## Installing Save the World

1. Open **Epic Games Launcher** or **Heroic Games Launcher** from the palette.
2. Sign in to your Epic account.
3. Find Fortnite in the library, and install it. Save the World is part of
   Fortnite, not a separate game.

The files go to the machine's disk. Heroic's and the Epic Games Launcher's
installs are separate. Use one of them for a game, not both.

## What the machine cannot do yet

The `games` machine has no graphics card, like every machine
([The guest template](hypervisor.md#the-guest-template)). The launchers' own windows and the
downloads are fine on the processor. A game that needs a card does not run
well: Mesa's software Vulkan draws it. The card is the
[gaming machine](gaming-machine.md)'s, and a PC with a second card can give
it to the Fortnite machine below.

## The Fortnite machine

Epic's [announcement](https://onlineservices.epicgames.com/news/eac-linux-v2-brings-fortnite-to-linux-in-beta)
says Fortnite runs on any distribution that meets Easy Anti-Cheat Linux v2's
[requirements](https://onlineservices.epicgames.com/news/introducing-easy-anti-cheat-linux-v2),
through the Epic Games Launcher and Proton. Epic checks how the system booted,
not what it is:

| Epic requires | What the Fortnite machine does |
| --- | --- |
| A kernel and modules signed with a key on Epic's list | Ubuntu 26.04's, signed by Canonical, which is on it. NVIDIA's modules come from `ubuntu-drivers`, signed by Canonical too, not built on the machine. |
| Secure Boot with those keys only | Firmware with Microsoft's keys, which start Ubuntu's own shim and GRUB. |
| TPM 2.0 and measured boot | An emulated TPM 2.0 (swtpm), which the firmware measures the boot into. |
| The IOMMU on, passthrough off | An emulated Intel IOMMU, and `intel_iommu=on iommu.passthrough=0` on the kernel's command line. The graphics card sits behind it. |
| Lockdown in integrity mode | `lockdown=integrity` |
| kexec off | `sysctl.kernel.kexec_load_disabled=1` |
| The BPF security module | `lsm=` as the kernel has it, plus `bpf` |

The host's own kernel is signed with LosOS's key, which is not on Epic's list,
so Fortnite could not start on the host either. A machine that boots a
distribution's kernel can. Epic is open to adding keys and says it intends to
make the list public.

This machine is the [gaming machine](gaming-machine.md) with Ubuntu in it
instead of Windows, so it gets the card a person reserves for it and the same
firmware, TPM and hidden-KVM settings. It needs a PC with a second graphics
card, an IOMMU turned on in the firmware, and a screen plugged into the card.

```console
$ losos-system start losos-gaming-reserve@0000:01:00.0
$ losos-gaming create --linux
$ losos-gaming start
```

`create --linux` downloads Ubuntu 26.04's cloud image, checks it against the
hash pinned in the program, grows its disk to 256 GiB and attaches a
provisioning CD. `start` boots it. Ubuntu then sets itself up, which takes a
while: the signed kernel, the Vulkan and GL drivers in both widths for Proton,
a session on the card's screen, Epic's launcher from Epic, and the boot options
above. The machine powers off when it is done. `virt-viewer gaming` shows its
progress, and `/var/log/losos-gaming-provision.log` in the machine has the log.

```console
$ losos-gaming ready
$ losos-gaming start
```

`ready` takes the installer's emulated screen and CD away. The machine now
boots straight into Epic's launcher on the card's screen. Sign in, install
Fortnite, and the launcher asks once to install Epic's anti-cheat service,
which the machine allows. Right Ctrl and left Ctrl together switch the
keyboard and pointer between the machine and the desktop, as in the
[gaming machine](gaming-machine.md#two-ways-to-see-it).

The Fortnite machine has no Looking Glass, because its host program is for
Windows. Its picture is on the screen plugged into the card.

> [!WARNING]
> None of this has been run against Epic's anti-cheat. The machine meets Epic's
> list as Epic wrote it, but it does so with an emulated TPM and IOMMU, and
> Epic has not said whether Easy Anti-Cheat accepts them. If the launcher
> refuses to start Fortnite, it says which check failed and does not ban the
> account. Tournaments are not supported on Linux. Epic's own account of it
> is the [Easy Anti-Cheat player guide](https://www.easy.ac/support/articles#linux-setup).
> Some anti-cheat systems refuse every virtual machine they detect, and
> whether playing in one is allowed is up to each game's terms of service.
> Playing there is your risk under those terms.

## Reference

| | |
| --- | --- |
| `losos-epic` | starts the Epic Games Launcher, downloading it first if needed |
| `losos-epic-fetch <dir>` | downloads the launcher into `<dir>` and unpacks it to `<dir>/app` |
| `~/.local/share/losos-epic` | the launcher's AppImage and its unpacked copy, in the machine |
| `~/.local/share/com.epicgames.eglv2` | the launcher's own data, Proton and installed games, in the machine |
| `losos-gaming create --linux [--disk-gib <n>]` | defines the Fortnite machine and downloads Ubuntu for it |
| `losos-gaming ready`, `start`, `status` | as for [the gaming machine](gaming-machine.md#reference) |
| `losos-gaming xml --linux [--installing]` | what `start` would define, for a look first |
