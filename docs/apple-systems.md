# iOS, iPadOS and watchOS app support

iOS, iPadOS and watchOS app support runs those systems on this desktop. Each
is an app in the app grid, `org.derisk.ios`, `org.derisk.ipados` and
`org.derisk.watchos`, and its screen opens in one window. There is no virtual
machine: the systems' own programs run as programs of this computer's.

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
| iPadOS | 27.2.1 | iPad mini (6th generation) | 10.5 GB | about as iOS |
| watchOS | 27.2 | Apple Watch Series 9 | 5 GB | not measured |

## The first time

**Set up** starts the person's own unit, `apple-system-setup@ios` for iOS,
through `ios-app-support setup`. The unit goes on while no window is open:

1. A card says what Apple's licence allows, and waits for **Set up iOS
   anyway** or **Cancel**. The answer is kept in
   `~/.local/state/ios-app-support`, so it asks once. A computer whose
   firmware says Apple made it is not asked.
2. It checks that there is room: 40 GB for iOS and iPadOS, 24 GB for watchOS.
   The most iOS took was 33 GB, before its download was removed.
3. It downloads from `updates.cdn-apple.com` the files it needs of the
   device's firmware, not the whole archive, and checks each against the
   archive's checksum. A download that was cut off goes on where it stopped.
4. `fwprep` decrypts them with the key Apple publishes for each file, and
   unpacks the system to `~/.local/share/ios-app-support/root`.

None of Apple's programs runs before the person presses **Start**.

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
| `idroid-daemon`, the hooks | Install apps and set the region inside iOS and iPadOS | iDroid's release |

The picture is drawn by the processor, and goes to the window through a
socket in the person's runtime folder. The mouse is a finger there, and the
keyboard a keyboard.

## What it can reach

The system runs in a sandbox made by bubblewrap. It sees its own folder and
`/nix/store`, and none of the person's files. Its network is its own, made by
[pasta](https://passt.top/): it reaches the internet, but not the services on
this computer's 127.0.0.1. Closing the window leaves the system running, and
**Stop** ends it.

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

watchOS has none of these, because iDroid builds no helpers for it.

## What does not run

- **Apps from the App Store.** Apple encrypts them for the device that bought
  them, and only that device's own chip holds the key.
- **Apps that ask Apple whether the device is real**, with App Attest or
  DeviceCheck. Many banks' apps do. The answer is signed by Apple with a key
  in the device's chip, and LosOS doesn't try to get around it.
- **tvOS, HomeView and macOS 27.** They need a graphics card, and iDroid's
  program for that runs on Android only. visionOS is not in iDroid.
