# iOS, iPadOS, watchOS, tvOS, HomeView and macOS 27 app support

App support runs iOS, iPadOS, watchOS, tvOS, HomeView and macOS for Apple
silicon on this desktop. Each is a page of
[Compatibility](android-apps.md#the-first-time), and its screen opens in one
window. There is no virtual machine: the systems' own programs run as programs of this computer's.

> [!IMPORTANT]
> Apple's licence lets these systems run only on Apple's own devices, so
> running one on a PC breaks that licence. App support says so before it
> downloads anything and waits for the person's answer. Nothing of Apple's is
> in the image: it downloads from Apple the first time.

The method, and the programs that carry it out, are
[iDroid](https://github.com/tiann/iDroid)'s, by its authors, under
GPL-3.0-or-later. iDroid runs the same systems on arm64 Android phones.

| App | System | It takes this computer for | Download | On the disk |
| --- | ------ | -------------------------- | -------- | ----------- |
| iOS | 27.2.1 | iPhone 14 | 10.8 GB | 22 GB |
| iPadOS | 27.2.1 | iPad mini (6th generation) | 10.5 GB | about 22 GB |
| watchOS | 27.2 | Apple Watch Series 9 | 5 GB | not measured |
| tvOS | 27.3 | Apple TV 4K (3rd generation) | 5 GB | 13 GB |
| HomeView | 27.3 | HomeView, the tabletop model | 7.4 GB | 14 GB |
| macOS 27 | 27.2.1 | MacBook Air (M1) | 13.7 GB | not measured |

macOS 27 is for Apple silicon alone. [macOS app support](macos-apps.md) runs
the last macOS for Intel in a virtual machine. Both are under **macOS** in
Compatibility, where **Version** picks one: **15 for Intel** or **27 for Apple
silicon**. Each is set up, started and stopped by itself.

## The first time

![The iOS page of Compatibility before it is set up: how much it downloads, an iPhone 14 as its device, and the Set up button](images/compatibility-ios.png)

**Set up** first says on the page what Apple's licence allows, and waits for
**Set up iOS anyway** or **Cancel**. Nothing has started until then, and Cancel
leaves the system as it was: not set up. The answer is kept in
`~/.local/state/ios-app-support`, so it asks once. A computer whose firmware
says Apple made it is not asked.

![The iOS page once Set up was pressed: what Apple's licence allows, with the buttons Set up iOS anyway and Cancel](images/compatibility-ios-licence.png)

A setup that begins elsewhere, such as when an `.ipa` is opened in Files, asks
with a card. The page shows the same question meanwhile, and an answer in either
place closes both ([how](#the-question)).

The setup itself is the person's own unit, `apple-system-setup@ios` for iOS. It
goes on while no window is open:

1. It checks that there is room: 40 GB for iOS and iPadOS, 24 GB for watchOS,
   26 GB for tvOS, 29 GB for HomeView and 65 GB for macOS.
   The most iOS took was 33 GB, tvOS 18 GB and HomeView 22 GB, before their
   downloads were removed.
2. It downloads from `updates.cdn-apple.com` the files it needs of the
   device's firmware, not the whole archive, and checks each against the
   archive's checksum. A download that was cut off goes on where it stopped.
   tvOS is one file, which `fwprep` checks block by block as it unpacks it.
3. `fwprep` decrypts them with the key Apple publishes for each file, and
   unpacks the system to `~/.local/share/ios-app-support/root`.

None of Apple's programs runs before the person presses **Start**.

### The question

`ios-app-support status` has the question beside the state, as `question`: a
`title`, a `text`, and `answers`, each with an `id` and a `label`. Compatibility
draws it, and hands the answer back with `ios-app-support answer yes` or
`answer no`. `answer` keeps it, closes the card if there is one, and starts the
setup after a yes. `macos-app-support` does the same, with the answers `macos`
and `puredarwin`.

## How it runs on a PC

An iPhone's programs are arm64 machine code that asks a kernel, XNU, for
everything else: files, memory, threads, messages and devices. `ikernel` is a
Linux program that answers those calls with Linux's own. It loads the
system's first program, `launchd`, which starts the rest, and each process of
the system is a process here. The files, the frameworks and the apps are
Apple's own, and only the kernel is replaced.

A PC cannot run arm64 code, so `ikernel` runs in
[QEMU's user mode](https://www.qemu.org/docs/master/user/main.html), which
translates the instructions and passes the system calls on. LosOS's changes
for that are in `nixos/pkgs/apple-systems/run-in-qemu.patch`: how it catches
the calls, how it starts a process, and the thread register that Linux keeps
for itself. A call costs about 5 µs on a 2020s server processor. The systems
run without pointer authentication, which QEMU has no per-process keys for.

| Program | What it does | From |
| ------- | ------------ | ---- |
| `apple-systems` | The setup, the units' work and the window | `src/apple-systems` |
| `ikernel` | Answers the system's calls to its kernel | iDroid, with the patch |
| `fwprep` | Unpacks the firmware and describes the device's hardware | iDroid, with the patch |
| `gpu-host` | Draws for tvOS, HomeView and macOS | iDroid, with [reims-vgpu](https://github.com/steelbrain/reims-vgpu) |
| `idroid-daemon`, the hooks | Install apps inside iOS, iPadOS and tvOS, and set the region of the first two | iDroid's release |

The picture goes to the window through a socket in the person's runtime
folder. The mouse is a finger there, and the keyboard a keyboard. On tvOS the
window is the touch surface of the remote, and the keyboard its buttons:

| Key | Button |
| --- | ------ |
| Arrows | Move |
| Enter | Select |
| Escape | Back |
| Home | TV |
| Space | Play and pause |

macOS has a mouse and a keyboard instead. The Super key is Command, Alt is
Option, and the mouse's buttons and wheel do what they do on a Mac. Its login
window asks for a password: the account that `fwprep` makes is `darwin`, and
so is its password.

## The graphics card

iOS, iPadOS and watchOS can draw with the processor alone, and do. tvOS,
HomeView and macOS draw with Metal, Apple's interface to its graphics chips. A
driver inside the system passes what they ask on to `gpu-host`, a program
beside the system, which translates the shaders and carries the work out with
Vulkan on this computer's graphics card. The changes that iDroid makes to
reims-vgpu and its shader translator, metal2vulkan, are applied when the image
is built (`nixos/pkgs/apple-systems/graphics.nix`).

A computer without a card draws with the processor, through Mesa's lavapipe,
and so does one whose driver lacks something Metal needs.

## What it can reach

The system runs in a sandbox made by bubblewrap. It sees its own folder and
`/nix/store`, and none of the person's files. tvOS, HomeView and macOS also
see the graphics card. Its network is its own, made by
[pasta](https://passt.top/): it reaches the internet, but not the services on
this computer's 127.0.0.1. Closing the window leaves the system running until
it [falls asleep](guest-sleep.md), and **Stop** ends it.

## Region, developer mode and apps

App support sets iOS and iPadOS up as follows before each start. All of it is
inside the system, and nothing of it is sent to Apple as proof of anything.

- **Region:** Slovakia, in the person's own language, with the location in
  Bratislava. The EU's rules let people in Slovakia install other app stores.
- **Developer mode:** on. `ikernel` answers for it, as Apple's kernel would.
- **Apps from a file:** open the `.ipa` in Files ([Packages](packages.md)), or
  run `ios-app-support install FILE.ipa`. `ikernel` does
  not check signatures, so an app that is not signed by Apple installs too.
- **Loopback:** the system has the address 10.7.0.1, where apps such as
  SideStore look for the device they run on.
- **Links:** `ios-app-support open-url URL` opens one in the system.

tvOS has the installer, the links, developer mode and the loopback address.
watchOS and HomeView have developer mode and the loopback address alone,
because iDroid builds no helpers for them. macOS has those two as well.
`macos-arm64-app-support install FILE.dmg` takes the apps out of a disk image
and puts them into `Downloads` there.

## What does not run

- **Apps from the App Store.** Apple encrypts them for the device that bought
  them, and only that device's own chip holds the key.
- **Apps that ask Apple whether the device is real**, with App Attest or
  DeviceCheck. Many banks' apps do. The answer is signed by Apple with a key
  in the device's chip, and LosOS doesn't try to get around it.
- **visionOS.** iDroid does not run it.
