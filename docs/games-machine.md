# The games machine

The games machine is where the Epic Games Launcher and Heroic Games Launcher
run. It is a [machine](hypervisor.md) of its own, so a game store's login, its
downloads and the games it installs stay out of the host and out of your other
machines. Fortnite Save the World installs here, from either launcher.

`nixos/modules/games-machine.nix` adds it, and `nixos/guest/games.nix` is what
runs in it. It is on x86-64 PCs only. Both launchers, and the Windows games
they run, are built for x86-64.

> [!NOTE]
> Fortnite does not run on Linux yet, and nothing here changes that. Epic's
> help page says so, and says Easy Anti-Cheat is being rebuilt for Linux
> first. Epic has not said when it will be ready. This machine is where you
> install it, sign in and keep it up to date until then. See
> [Fortnite on Linux](#fortnite-on-linux).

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

The machine has no graphics card, like every machine
([The guest template](hypervisor.md#the-guest-template)). The launchers' own windows and the
downloads are fine on the processor. A game that needs a card does not run
well: Mesa's software Vulkan draws it. The card is the
[gaming machine](gaming-machine.md)'s. A PC with a second card can give it to
that machine, which is Windows.

## Fortnite on Linux

Epic's [help page](https://www.epicgames.com/help/c-34254770/c-33726977/can-i-play-fortnite-on-linux-a22610900)
says Fortnite is not available on Linux, and that Epic is rebuilding Easy
Anti-Cheat and working with distribution maintainers on security
requirements first. Epic's tech blog lists them as a signed kernel and signed
kernel modules, Secure Boot with attestation, a TPM 2.0 with measured boot,
the IOMMU, kernel lockdown in integrity mode, kexec off and the BPF LSM. Epic
says these will change.

The host already has several: a signed kernel and modules, the IOMMU and
lockdown ([Kernel hardening](kernel-hardening.md)), and Secure Boot
([Secure Boot](secure-boot.md)). The machine is not set up to meet them.
Whether Epic will accept a virtual machine at all is Epic's
choice. Some anti-cheat systems refuse every machine they detect.

Until Epic ships it, the machine's job is the one above. What Fortnite needs
when it does ship, and where it can run, is Epic's to say.

## Reference

| | |
| --- | --- |
| `losos-epic` | starts the Epic Games Launcher, downloading it first if needed |
| `losos-epic-fetch <dir>` | downloads the launcher into `<dir>` and unpacks it to `<dir>/app` |
| `~/.local/share/losos-epic` | the launcher's AppImage and its unpacked copy, in the machine |
| `~/.local/share/com.epicgames.eglv2` | the launcher's own data, Proton and installed games, in the machine |
