# What is not done

The known gaps, grouped by area. Each item links to the page that describes the
working part.

## Boot, install and updates

- Testing. Every CI run boots the x86_64 image in QEMU with `nix flake check`,
  under UEFI and SeaBIOS ("Tested" in [Boot loader](boot-loaders.md)). That
  covers first-boot partitioning, finding root, dm-verity `/usr`, boot counting
  and blessing a new UKI, laptop hibernate and resume with a TPM, and the
  installer ISO under both firmwares, including its disk layout and the
  encrypted root. Not yet seen: an install that runs from the ISO's release
  through to the installed disk's first boot (the installer test stops at the
  download, so the menu `losos-limine-menu` writes after it is only checked on
  synthetic disks), a running system taking an update from the channel and
  booting it (the tests rename a UKI to fake one), and any of it on a real PC.
- A complete image build. CI builds release images within its runner time
  budget. Local builds may take longer.
- A recovery shell under UEFI. The root shell from
  [When something goes wrong](troubleshooting.md#no-one-can-administer-the-machine)
  edits a BIOS entry's command line in Limine. A UEFI entry chainloads the UKI
  and has no command line, and a UKI only takes kernel arguments as a
  replacement for its whole command line. So PCs under UEFI have no way to
  the shell since the switch from GRUB to Limine.
- A PIN at startup. Only [the installer](installer.md#asking-for-a-pin-at-startup)
  encrypts root with a TPM and PIN. A written image, first-boot setup and the
  Windows installer leave root plain, and a factory reset recreates root plain
  from `disk.nix`. The TPM slot is bound to no PCRs until the UKIs are signed.
  The VM test unlocks the installed root with `systemd-cryptsetup` next to the
  installer, but no test boots an installed system through the PIN prompt yet,
  because that needs a release to install. Settings can't change the PIN.
  Use `systemd-cryptenroll --wipe-slot=tpm2 --tpm2-device=auto --tpm2-with-pin=yes --tpm2-pcrs=`
  with the recovery key.
- [Several disks](layout.md#more-than-one-disk). They are joined, not
  mirrored, and only when installing: Settings cannot add a disk, take one out
  or replace one that failed. With one missing the
  system [stops at a text screen](layout.md#when-a-disk-is-missing) that lists
  the disks it did find; it cannot name the missing one, and a system whose
  disk broke for good can only be installed again. The
  [Windows installer](windows-installer.md) and
  [LosOS's layout](installer.md#installing-lososs-layout) take one disk. No
  real PC has been installed this way yet.
- Signing keys. There is no key rotation. A new key needs an update signed by
  the old key that carries both. As in the pm tree, a key belongs to whoever
  owns the machine.
- A shim of LosOS's own. [Secure Boot](secure-boot.md) uses Fedora's
  Microsoft-signed shim, because LosOS's shim has not been through
  shim-review. Each PC enrolls LosOS's key in MokManager once. Releases are signed only once the `SECURE_BOOT_KEY` secret and
  `nixos/keys/secure-boot.crt` are both in place.
- The installer's own programs under Secure Boot. The signature on the ISO
  covers its kernel and initrd, not the squashfs its programs are in, which is
  found by volume label and mounted without a hash. An altered stick can run
  altered programs under the signed kernel
  ([Secure Boot](secure-boot.md)). The fix is a dm-verity hash of the squashfs
  on the UKI's command line, as `/usr` has.
- Refusing an older release at the PC. Someone at the keyboard can start the
  previous version, which has to work after a bad update, or put an older
  signed boot loader or UKI on the ESP. The boot loaders of before 25 December
  2026 start kernels nobody signed, with Secure Boot on. The top bar says when
  an older version runs
  ([Releases](releases.md#knowing-that-a-release-is-the-newest)), and nothing
  stops it. shim can refuse the old boot loaders through a list in the
  firmware. That waits for an install test with Secure Boot on.
- Hibernation. No machine hibernates: the locked-down kernel refuses, and
  mainline Linux can't authenticate a hibernation image well enough
  ([Hibernation](hibernation.md)).
- sysext. Extensions merge into `/usr`, which holds little but the Nix store,
  so an extension can add a program but not replace one.
- Counting how many LosOS Desktops are in use, which is [shelved](pings.md).
- Turning the [choice screens](choice-screens.md) on. derisk has them, but the
  [pings](pings.md) can't tell how many users the EU has, and nothing else does.
- Hiding the IP address of a [ping](pings.md#what-the-network-still-sees) from
  the host of the service.
- Systems installed from an image built with a proxy URL, which are the
  releases up to 23 October 2026. They ask that proxy for updates and send it
  the [pings of that time](pings.md#older-systems), not the one on Render. The nightly of 10 October asks
  `proxy.losos-desktop.dasmat.us`, which has no DNS record any more. The later
  ones ask a deployment on Vercel that still answers with the nightly of 17
  October. They get newer versions when they are reinstalled, or when what
  they ask passes on to the proxy on Render.
- Choosing a cadence with a proxy. An image built with `LOSOS_PROXY_URL` names
  the proxy's `/updates/<cadence>/<arch>/` in its sysupdate transfers in
  `/usr`. Settings still lists the cadences, but `losos-update-channel` only
  exists for GitHub Releases updates, so the page says
  [the choice](releases.md#choosing-a-cadence) is not available.
- [The Windows installer](windows-installer.md) has not run on Windows. Its
  install was checked against a disk image laid out like Windows', which then
  booted. The Windows half (shrinking C:, partition table IOCTLs, mounting the
  ESP, firmware variables and BitLocker) has only been compiled. Also:
  - Secure Boot must be off. The installer registers Limine with the firmware
    directly and does not yet install shim, MokManager and the certificate
    ([Secure Boot](secure-boot.md)).
  - The `.exe` has no Authenticode signature, so SmartScreen warns.
  - Windows updates that grow the recovery partition, as KB5034441 did, shrink
    C: to make room. With LosOS behind C: they fail, as on any disk with no
    free space after C:.
  - Some firmware and Windows updates put Windows Boot Manager first again.
    LosOS moves its entry back each time it starts. Until then Windows boots by
    default, and LosOS is in the firmware boot menu.
- [Updating the installer itself](installer.md#updating-the-installer-itself).
  The ISO looks for a newer installer and derisk shows no page to take it, so
  it needs a command in the root shell. No real PC has been updated this way.
- [Installer reports](installer.md#reporting-a-failed-install) cover only a
  failed install. The backend writes them, so nothing is reported when the
  backend itself stops or derisk crashes. A report needs a GitHub account and a
  second device or browser to approve the sign-in. The GitHub App and
  `LOSOS_REPORT_CLIENT_ID` are set up, but no report has reached the real
  GitHub: the tests sign in to a stand-in.

## Hardware

- NVIDIA. The [driver choice](drivers.md) was tested in a VM with a report
  naming an RTX 4090. No NVIDIA card has run the image. Untested: the open
  module taking a card, derisk's compositor on it, explicit sync, suspend,
  VA-API, hardened_malloc under NVIDIA's libraries, those libraries in apps
  that [may make no machine code](jit.md), and dual-GPU laptops. With
  an NVIDIA card and another GPU, derisk draws on the boot display, and nothing
  offloads apps to the other.
- More than one display. `derisk display-manager` starts `derisk greeter` (the
  lock screen as login screen) and, after login, `derisk session --execute`
  (`nixos/modules/display-manager.nix`). Each takes the seat from logind and scans out
  through DRM/KMS. mcsapi drives every connector on the card it opens and
  follows displays plugged in or out of that card, but all of them show the
  same frame: there is no extended desktop, and a display on another card
  stays dark. `losos-kms` picks the card that actually has a display on it at
  each greeter and session start (`nixos/modules/kms.nix`); the choice has not
  been tried on a real dual-GPU machine. There is no separate CPU compositor
  renderer in pinned derisk/mcsapi: the processor draws by default, which is
  Mesa llvmpipe under the existing EGL/GBM path ([rendering](rendering.md)),
  and no real card has run it yet; the VM tests are llvmpipe all the way. Apps
  drawing on the card meanwhile have run only with QEMU's virtual 3D card.
  With NVIDIA's own OpenGL, that an app switched off in Settings > Graphics
  card stays off it is untried, and so is that the desktop's own windows do.
  X11 apps run through xwayland-satellite, a user unit started with the session. It has served an X11 client under headless weston,
  not yet under derisk's compositor.
- Wi-Fi, Bluetooth and power modes in Settings. The **Network** page uses
  NetworkManager, which lets the `networkmanager` group change networks.
  First-boot setup adds its account to that group. An older account isn't in
  it, and its Network page says so until an administrator runs
  `losos-admin-call call losos-account administrator <user> < /dev/null`, or
  `standard` for someone who isn't one, which adds it. The
  **Bluetooth** page pairs without prompting, so devices that need a passkey
  typed or compared don't pair. None of the three pages has run against a real
  adapter or `power-profiles-daemon` on hardware. The palette's Power Mode rows
  ran against the daemon's placeholder driver on a private bus, which has no
  Performance profile.
- The [notch lookup](notch.md) has never run on a real laptop with a notch. It
  was tried with the names of nine laptops, and missed the notch of one.
- [Battery](battery.md) saving has never run on real hardware: not the
  `powertop --auto-tune` and ASPM changes and their undo, not the Intel,
  Ryzen or AMD GPU undervolts. The offsets are guesses small enough to be safe
  on most chips, and a CPU that locks the interface is only logged. Settings
  has no page for it, so the options live in the configuration. Lockdown is
  off by default for the Intel undervolt's sake.
- gnome-control-center is gone, with its two patches. What they added, the
  security report and factory reset, is on the **System** page of derisk
  Settings. Only UEFI machines offer factory reset, because systemd's reset
  request needs UEFI. Neither has been tried on hardware.
- [Peripherals](peripherals.md) in their machines:
  - Bluetooth headphones pair and connect in sys-bluetooth, but there is no
    PipeWire there and no path for their sound to the host.
  - Cameras reach host apps at 1280x720 only, and a camera's microphone goes to
    its machine, where nothing carries the sound to the host.
  - A printer's scanner goes to its machine, and nothing there scans. A printer
    with no Gutenprint or CUPS driver that speaks neither IPP over USB,
    PostScript nor PCL gets no queue.
  - A keyboard or mouse on a port a USB machine holds reaches the host over USB/IP,
    so the host parses its HID descriptors. Qubes's input proxy, which passes
    only key and pointer events, is not done.
  - A Bluetooth radio on UART or SDIO, as in some tablets, stays on the
    host, and Settings doesn't see it.
  - All of it has run only in VMs: the router, the USB machines and a receiving
    machine nested in QEMU, and controller passthrough through QEMU's emulated IOMMU
    (`nixos/tests/peripherals.nix`). None of it has met real USB controllers or
    a real Bluetooth radio.

## Machines

- The guest template. Only a reduced [guest](hypervisor.md), without Danube,
  Flatpak and the Calculator, has booted, and no machine window has reached a
  desktop through it yet. It is a second NixOS in `/usr` with its own copies of
  store paths the host also has (Mesa, Danube, fonts), taking room from the
  8 GiB `/usr` slot. Sharing the host's store over virtiofs would save that.
  A machine's disk grows once, to its creation size, and nothing enlarges an
  existing disk. Portal dialogs in a machine now come from the
  [portal machine](portal-machine.md), untried with a real app.
- Labels on the network cover `virbr0` only. A machine that was given
  another network is not filtered there, and on a PC with a public address a red
  machine is not kept from it. A new label applies at the machine's next start
  ([Labels on the network](hypervisor.md#labels-on-the-network)).
- [Flatpak apps](flatpak-apps.md). The X server and waypipe of an app that
  uses X11 run outside of Flatpak's sandbox.
- [Containers for downloaded files](app-machines.md). derisk's own apps open
  downloaded files without one. Apps in one find no devices on the local
  network by themselves ([Finding
  devices](flatpak-apps.md#finding-devices-on-the-network)). They draw on an
  AMD or Intel graphics card, which no test does with a real one, and on the
  processor with NVIDIA's own driver. Their windows are copied to the desktop,
  so Flathub games run slower than they would without a machine, and they
  decode video on the processor. Screen sharing and the camera don't work in
  them, because an open file cannot cross into a machine. Apps leave the old
  Flatpak machine by themselves only for administrators, because anyone else
  would get an unexpected password dialog.
- [Folders for Flatpak apps](flatpak-folders.md). The question has been seen
  with the GTK portal backend itself, and a VM test sends one through the
  portal machine, but nobody has seen it on a real PC. An app cannot hand a file from such a folder to a portal. The
  screen, the graphics card, the network and PulseAudio have no question.
- [The terminal's container](terminal-container.md). Programs in it draw their
  windows on the processor and have no sound. It has no drives or memory cards,
  and a folder made after it started is missing until it starts again.
- [Packages](packages.md). Nothing has been handed to a real macOS or iOS
  through the portal. An Android app in several files (`.xapk`, `.apks`,
  `.apkm`) is refused, though the Store installs such apps. PureDarwin takes no
  packages. An app in [a container](app-machines.md) can't ask, because
  an open file cannot cross into a machine.
- Windows and other distributions. No Windows has been installed from the
  Windows tools CD, so its answer file, drivers and first sign-in have only
  been read. The Linux tools CD's `setup.sh` has not run in any distribution.
  The desktop's window with a machine's own screen has not been tried with a
  real installer
  ([Machines from an installer CD](hypervisor.md#machines-from-an-installer-cd)).
- [The network machine](network-machine.md) and [the files machine](files-machine.md):
  - VFIO card handover has only run in QEMU. The VM test runs the no-IOMMU
    fallback.
  - sys-net forwards IPv4 only, so the host has no IPv6 through it. The edge
    tunnel is IPv4 only too.
  - The keyboard's Wi-Fi and airplane keys reach the host's rfkill, not the
    machine's. The Wi-Fi switch in Settings works.
  - The edge exit has a command, `losos-edge`, but no row in Settings. sys-net
    checks no gateway's passport, so an edge on the network is a gateway on its
    own word. It is only ever the way to the official edges it lists, never the
    exit.
  - The [VPN](vpn.md) has a command, `losos-vpn`, but no row in Settings, and
    the host learns only whether sys-vpn runs, not whether its tunnel is up.
  - In schizo mode with a VPN, the provider's endpoint must be an address, not
    a name: sys-vpn would ask Tor for the name, and Tor goes out through
    sys-vpn. Windscribe's files use names.
  - Without an IOMMU, the host's NetworkManager keeps the saved networks and
    sys-net keeps none.
  - Network shares have a command, `losos-shares`, but no page in Settings or
    Files. WebDAV has not been tried against a server.
  - An encrypted drive opens with a password or a recovery key only. A drive
    that needs a TPM, a smart card or a key file, or that has LVM inside, does
    not open.
  - `sftp-server` in sys-files is not chrooted to the volume it serves. Only
    the host can ask for a volume.
- [Schizo mode](schizo-mode.md) doesn't follow a company's box. The code that
  asks the box is there (`src/losos-login-bridge/src/schizo.rs`), but nothing
  runs it. Before anything does, it has to leave alone a mode the person turned
  on themselves, which today it would turn off.
- [The portal machine](portal-machine.md):
  - Its dialogs open as separate windows, not attached to the app's window,
    which is on another machine's display.
  - Write-back permissions last until the host restarts. After that, saving a
    copy a machine got earlier changes only the copy.
  - A folder picked for a machine syncs back file by file. An empty folder
    reaches the host only once it has a file, and links made in the copy stay
    in the machine.
  - Changes on the host to a picked folder after the copy don't reach the
    machine.
  - A machine's app that asks to keep the screen on through the Inhibit
    portal is not heard, and some portals have no backend. [Portal backends](portal-backends.md#gaps)
    lists each gap.
- The LosOS boxes machine routes other machines' connections to a box only on
  ports 80 and 443, by name. An app's own port on a box is reached directly,
  and a machine that knows a box's address can bypass the
  [LosOS boxes](losos-boxes.md) machine. Its keyring has no sign-in to unlock
  it, so the first `losos` command that stores a key or token asks for a
  keyring password in a machine window. Nothing creates the machine
  automatically: you create it from the template. It has not met a real box on
  a real LAN: the machines test boots a stand-in box, and the real box in
  `nixos/tests/losos-box.nix` is found by a desktop with no machine. Away from
  home only `losos`, palette search and LosOS Cloud's link reach a box, through
  its edge. Backups and other machines' connections need the box's own network.
- [The LosOS app](losos-boxes.md#the-losos-app) 0.9.1 ends with its window. The
  release after it goes on syncing without one, behind an icon in the top bar.
- [Backups to a LosOS box](backup.md) keep one copy of repositories. LosOS
  cloud keeps old versions and the trash, but LosOS Repos keeps only each
  branch's latest state, and only the configs repository has history. A
  repository deleted at home stays on the box. Symbolic links are recorded for
  restore, and Git LFS objects are uploaded. A box with HTTPS turned off
  (`losos.tls.enable`) can't be backed up to. Only an administrator's run can
  start a stopped LosOS boxes machine. A box older than LosOS Login's backup
  sign-in offers password sign-in to LosOS cloud, and without a LosOS Repos token
  repositories go to LosOS cloud as files. The test uses both a stand-in and a
  real box.
- [The gaming machine](gaming-machine.md) needs a second graphics card:
  - A PC with one card can't hand it over and take it back while the desktop
    waits on the processor.
  - Settings has no page yet. Use `losos-gaming` and
    `losos-system start losos-gaming-reserve@<address>`.
  - It hasn't run with a real card: the VM test defines the machine and checks
    the boot unit without a card to move.
  - Disks and other devices still carry QEMU's names, which some anti-cheats
    look for.
- [The Fortnite machine](games-machine.md#the-fortnite-machine) has not run:
  - Nobody has started it against Epic's anti-cheat, so whether Easy Anti-Cheat
    Linux v2 accepts an emulated TPM and IOMMU is not known.
  - The provisioning script is checked only for shell syntax and for package
    names that exist in Ubuntu 26.04, not by booting it. The VM test checks
    that the machines' keeper takes its definition.
  - It is pinned to one dated Ubuntu image. A new image needs a new hash in
    `src/losos-gaming/src/linux.rs`.
  - Its picture is on the card's screen only. Looking Glass needs its host
    program for Linux built, which Ubuntu does not package.

## Apps

- Typing Chinese, Japanese and Korean. The text shows everywhere, and
  derisk's compositor passes on what an input method types, but the image has
  no input method, so there is nothing that turns keys into those characters.
- [Danube](danube.md) extensions can't see requests through `webRequest`, talk
  to native programs, or use cookies, context menus, history, bookmarks or the
  side panel (see its "Extensions" section). Stopped downloads can't resume.
  Its GPUI window gets no touch events at the
  pinned revision, so a touchscreen can't scroll or tap a page yet.
- [Ad blocking](adblock.md) applies a filter list's URL and element rules in
  Danube only. Other apps get only blocked domains, and a program with its own
  DNS over HTTPS skips it.
- [Encrypted DNS](adblock.md#encrypted-dns) hides names from the network but
  not from the resolver (Quad9 or Mullvad by default). Queries are not padded
  (RFC 8467), so their sizes hint at the names, and the TLS fingerprint is
  rustls', not a browser's. Only Tor hides names from both.
- Slovak eID beyond signing in. The eID klient runs in a machine and signs in
  to slovensko.sk ([The Slovak eID](tokens.md#the-slovak-eid)). D.Signer, in
  the same download, is not set up, and the klient is x86_64 only. Nobody has
  signed in with a real card through a machine, or to the computer itself
  ([Signing in with the eID](tokens.md#signing-in-with-the-eid)). Settings has
  no row for eID sign-in. `losos-eid-signin` sets it up.
- [The Agent](agent.md). The image carries neither Claude Code (unfree in
  nixpkgs) nor the Rust toolchain for previews. You install `claude`, and
  `cargo`, first. The Agent works on a copy of
  the folder you pick, so host changes appear only when you pick the folder
  again. The machine has no Nix, so `nix_build` fails
  there. Files the Agent opens, such as an artifact, stay in the machine,
  because only web links open on the desktop. The machine draws in software.
  Nothing shows it running or stops it, except closing the Agent and waiting
  ten minutes.
- File content search. `derisk-index` reads plain text, PDFs, OpenDocument and
  Office Open XML. It can't read text in pictures or scanned PDFs (that needs
  OCR) or old binary `.doc`, `.xls` and `.ppt`. Those are found by name only.
  It indexes the first MiB of each file's text, and skips hidden files and
  anything `.gitignore` excludes unless Settings names their folder.
- [Router](router.md) hasn't opened a document in a real Word. Android's apps
  and those of iOS and Apple's other systems can't be handed a file yet. What
  you save in Windows outside your home, in macOS or in PureDarwin is watched
  until you sign out, because those systems don't tell when an app ends.
- [Discs and archives](packages.md#discs-and-archives) with an installer have
  only been handed to a stand-in for Windows, so no Office disc has been
  installed yet. A disc file
  without an installer, such as one with pictures, opens in nothing.
- [Windows app support](windows-apps.md) hasn't set up Windows on a real PC.
  The setup and rootless Podman ran, but dockur's Windows needs
  KVM, which the build sessions lacked. `windows-app-server` has run on GitHub's
  Windows runner, not yet inside a dockur Windows. Windows encodes H.264 on the
  processor, on every PC. USB passthrough is not offered, the
  pointer is always the arrow, and only text crosses the clipboard. Apps that
  draw their own menus (browsers, Office, Store apps) have none to show in the
  global menu. Windows is not activated.
- [Windows apps on the graphics card](windows-graphics.md) has drawn with
  Mesa's software driver in place of a card, never yet with a real one. Apps
  from the Store draw on the processor. So does everything on a PC with
  NVIDIA's own driver.
- [App windows](app-windows.md) has run on GitHub's Macs, from scripts and from
  LosOS booted in a VM on them. Pictures go to the compositor through shared
  memory, not GPU buffers. The pointer is always the arrow, only text crosses
  the clipboard, and drag and drop and sound stay in the guest. A Mac package
  downloaded in another machine stays there. Only this desktop hands packages
  to macOS.
- [macOS app support](macos-apps.md) hasn't set up macOS. The project
  tests macOS only on Apple hardware, because Apple's licence allows it
  nowhere else, and CI's Macs run macOS. The installer inside macOS builds
  the app server with Rust and Apple's command line tools instead of
  installing a prebuilt one. macOS draws without the graphics card until
  dockur/macos releases an image with Reims vGPU.
- [PureDarwin](macos-apps.md#puredarwin) has only run emulated, with a
  software driver in place of a graphics card. Nobody has tried it here on a
  real card or with KVM. Its apps' pictures come through shared memory. Sound
  doesn't cross between them and this desktop: it plays only while
  PureDarwin's own screen is open. An app that a Mac keeps running after its
  last window has closed does so here too, unseen. A new release needs a new version and
  checksum in `nixos/pkgs/puredarwin.nix`, and its kernel extension checked
  against it.
- [App support for iOS and Apple's other systems](apple-systems.md) hasn't
  started a system of Apple's. The project doesn't start them on hardware that
  Apple didn't make, so its tests download and unpack iOS and watchOS, and run
  a program of our own the same way. tvOS, HomeView and macOS for Apple silicon
  haven't been downloaded either, and their graphics host has only started with
  lavapipe, for a program that draws without Metal. iDroid calls its macOS
  experimental. Sound, the camera and the battery's level don't
  reach the system. Files and the clipboard don't cross between it and this
  desktop, and its apps don't open in windows of their own. A new release of
  Apple's needs new addresses and sizes in `src/apple-systems/src/firmware.rs`.
- [App support for Ubuntu and Fedora](linux-apps.md) has only run emulated,
  without KVM and without a graphics card. An app's notifications, its
  tray icon and links it opens stay in the machine, and so does the language:
  apps are in English until you install yours there. The camera doesn't
  reach it. AppImages and Snap packages don't open from Files.
  The Store doesn't list Ubuntu's or Fedora's apps.
- arm64 macOS. The image doesn't build `qemu-vmapple` or Reims, and stock QEMU
  has no `vmapple` machine. Nobody has booted macOS on the old port, and
  nothing in derisk starts it ([arm64 macOS machines](macos-arm64.md)).
- [Android app support](android-apps.md) boots its Pixel and opens an app's
  display in CI, on a KVM runner with no GPU, drawing with `-gpu host` through
  Mesa's llvmpipe. No CI run has had a real GPU, and Vulkan through gfxstream
  is only on with one ([The GPU](android-apps.md#the-gpu)). Google Play needs
  you to sign in to a Google account on the Pixel first. The Pixel has no
  camera and no USB passthrough. Its windows have no colour, because they come
  from scrcpy on the desktop, not from a machine.
- [Focus mode](focus-mode.md) pauses background work, but the desktop's bar
  and dock stay visible: a program's full-screen request doesn't hide them yet.
- [Desktop reports](reporting.md) see only some problems. A window counts as
  hung only when it misses the ping a click or key sends, so an untouched hung
  window goes unnoticed. Only Settings reports an action that never finished,
  and only for Bluetooth pairing, a backup and a factory reset request. Nothing
  is reported when derisk itself crashes.
- derisk's portal. Screen sharing through xdg-desktop-portal-wlr copies frames
  to shared memory, not dma-bufs. A shared window is cut out of the screen, so
  anything covering it is shared too. The colour and area pickers show a frozen
  screenshot. They were tried under X11, not in a derisk session, and neither
  was the lock screen's picture.
