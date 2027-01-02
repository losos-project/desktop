# What is not done

The known gaps, grouped by area, as a checklist. An empty box is something that
is still missing or has never been tried. A ticked box is done. Each topic links
to the page that describes the working part.

The change that finishes a point ticks its box here and leaves the point on the
page. A point is done when a test, a CI run or a person has shown that it works,
not when its code is written. A new gap gets a box of its own.

## Boot, install and updates

### [Boot tests](boot-loaders.md)

Every CI run boots the x86_64 image in QEMU with `nix flake check`.

- [x] Boot under UEFI and under SeaBIOS.
- [x] First-boot partitioning, finding root, and dm-verity on `/usr`.
- [x] Boot counting, and blessing a new UKI.
- [x] The installer ISO under both firmwares, with its disk layout and the
      encrypted root.
- [x] An install from the ISO's release through to the installed disk's first
      boot. Done by hand in a VM with the nightlies of 25, 26 and 31 December
      2026 and 1 January 2027.
- [ ] The same install in CI. The installer test stops at the download, so the
      menu `losos-limine-menu` writes after it is only checked on synthetic
      disks.
- [ ] A running system that takes an update from the channel and boots it. The
      `update` test writes one from a channel of its own onto the slots of a
      second disk, but never boots it.
- [ ] An install, a boot and an update on a real PC.

### [Image builds](building.md)

- [x] Build the complete image in CI, within the runner's time. Every nightly
      comes from there. A local build may take longer.

### [Recovery shell](troubleshooting.md#no-one-can-administer-the-machine)

On a BIOS PC, an entry's command line can be edited in Limine for a root shell.

- [ ] A root shell under UEFI. An entry there starts the UKI and has no command
      line, and a UKI only takes kernel arguments as a replacement for its whole
      command line. There has been no way to the shell since the switch from
      GRUB to Limine.

### [A PIN at startup](installer.md#asking-for-a-pin-at-startup)

- [x] Encrypt root with a TPM and a PIN in the installer. The VM test unlocks
      the installed root with `systemd-cryptsetup`, next to the installer.
- [ ] Encrypt root in a written image, in first-boot setup and in the Windows
      installer, and keep it encrypted in a factory reset, which recreates it
      plain from `disk.nix`.
- [ ] Bind the TPM slot to PCRs. It is bound to none until the UKIs are signed.
- [ ] Boot an installed system through the PIN prompt in a test. That needs a
      release to install.
- [ ] Change the PIN in Settings. Until then, use
      `systemd-cryptenroll --wipe-slot=tpm2 --tpm2-device=auto --tpm2-with-pin=yes --tpm2-pcrs=`
      with the recovery key.

### [Several disks](layout.md#more-than-one-disk)

- [x] Join several disks when installing.
- [ ] Mirror them, so that one may break.
- [ ] Add a disk, take one out or replace a failed one in Settings.
- [ ] Name the missing disk. With one missing, the system
      [stops at a text screen](layout.md#when-a-disk-is-missing) that lists only
      the disks it did find.
- [ ] Repair a system whose disk broke for good. It can only be installed again.
- [ ] Take several disks in the [Windows installer](windows-installer.md) and in
      [LosOS's layout](installer.md#installing-lososs-layout).
- [ ] Install a real PC this way.

### [Signing keys](binary-cache.md#replacing-the-update-key)

As in the pm tree, a key belongs to whoever owns the machine.

- [x] Carry the next update key in a release that the old one signed, so that
      machines take releases signed by either.
- [ ] Replace the key on installed machines. Nobody has done it yet.

### [Secure Boot](secure-boot.md)

- [ ] A shim of LosOS's own. The image uses Fedora's Microsoft-signed shim,
      because LosOS's has not been through shim-review, and each PC enrolls
      LosOS's key in MokManager once. Releases are signed only with both the
      `SECURE_BOOT_KEY` secret and `nixos/keys/secure-boot.crt` in place.
- [ ] Check the installer's own programs. The signature on the ISO covers its
      kernel and initrd, not the squashfs its programs are in, which is found by
      volume label and mounted without a hash. An altered stick can run altered
      programs under the signed kernel. The fix is a dm-verity hash of the
      squashfs on the UKI's command line, as `/usr` has.

### [Attestations](releases.md#attestations)

- [x] Refuse a release that GitHub has not attested, on an installed system and
      in both installers.
- [ ] A release with LosOS's own attestation of each file. The step that makes
      it is in `ci.yml`, and no release has come out of it yet.
- [ ] Check LosOS's own attestation on the PC as well. It would refuse a file
      that CI did not build, even when it was released here. Its certificates
      and its log are the public Sigstore's, which `src/losos-attestation` does
      not read, and a release without one could then not go out.

### [Older releases](releases.md#knowing-that-a-release-is-the-newest)

- [x] Say in the top bar that a PC runs an older version than before, or hasn't
      heard for a week that it has the newest.
- [x] Refuse the boot loaders of before 25 December 2026
      ([Secure Boot](secure-boot.md#old-boot-loaders-are-refused)).
- [ ] Refuse an older release. Someone at the keyboard can start the previous
      version, which has to work after a bad update, or put an older signed UKI on
      the ESP.

### [Hibernation](hibernation.md)

- [ ] Hibernate. The image no longer carries the parts that did it. Mainline
      Linux can't authenticate a hibernation image well enough, and a build with
      lockdown on refuses in any mode.

### sysext

- [ ] Replace a program of the system with an extension. Extensions merge into
      `/usr`, which holds little but the Nix store, so one can only add a
      program.

### [Counting and choice screens](pings.md)

- [ ] Count how many LosOS Desktops are in use. This is shelved.
- [ ] Hide the IP address of a [ping](pings.md#what-the-network-still-sees) from
      the host of the service.
- [ ] Turn the [choice screens](choice-screens.md) on. derisk has them, but
      nothing tells how many users the EU has.

### Updates through a proxy

- [ ] Update systems installed from the releases up to 23 October 2026, whose
      image was built with a proxy URL. They ask that proxy for updates and send
      it the [pings of that time](pings.md#older-systems). The nightly of 10
      October asks `proxy.losos-desktop.dasmat.us`, which has no DNS record any
      more. The later ones ask a deployment on Vercel that still answers with
      the nightly of 17 October. They get newer versions when they are
      reinstalled, or when what they ask passes on to the proxy on Render.
- [ ] Choose a cadence with a proxy. An image built with `LOSOS_PROXY_URL` names
      the proxy's `/updates/<cadence>/<arch>/` in its transfers in `/usr`.
      `losos-update-channel` only exists for updates from GitHub Releases, so
      Settings lists the cadences and says that
      [the choice](releases.md#choosing-a-cadence) is not available.

### [The Windows installer](windows-installer.md)

- [x] Install onto a disk image laid out like Windows', and boot it.
- [ ] Run on Windows. Shrinking C:, the partition table calls, mounting the ESP,
      the firmware variables and BitLocker have only been compiled.
- [ ] Install with Secure Boot on. It registers Limine with the firmware
      directly and doesn't install shim, MokManager and the certificate.
- [ ] Sign the `.exe` with Authenticode, so that SmartScreen doesn't warn.
- [ ] Leave room for Windows updates that grow the recovery partition, as
      KB5034441 did. They shrink C: for it, and fail with LosOS behind C:, as on
      any disk with no free space there.
- [ ] Stay first in the boot order. Some firmware and Windows updates put
      Windows Boot Manager first again. LosOS moves its entry back each time it
      starts. Until then it is in the firmware's boot menu.

### [The installer's own updates and reports](installer.md)

- [ ] A page in derisk to take
      [a newer installer](installer.md#updating-the-installer-itself). The ISO
      looks for one, but taking it needs a command in the root shell.
- [ ] Update the installer on a real PC.
- [x] [Report](installer.md#reporting-a-failed-install) a failed install. The
      tests sign in to a stand-in for GitHub.
- [ ] Get a report to the real GitHub. The GitHub App and
      `LOSOS_REPORT_CLIENT_ID` are set up, but none has arrived.
- [ ] Report when the backend itself stops or derisk crashes.
- [ ] Report without a GitHub account and a second device or browser.

## Hardware

### [NVIDIA](drivers.md#nvidia)

No NVIDIA card has run the image.

- [x] Choose the driver, in a VM with a report naming an RTX 4090.
- [ ] The open kernel module taking a card.
- [ ] derisk's compositor on it, with explicit sync.
- [ ] Machines [drawing on it](drivers.md#one-nvidia-card-for-the-desktop-and-the-machines)
      beside the desktop. That was built from what Mesa, QEMU and others report.
- [ ] Suspend.
- [ ] VA-API.
- [ ] hardened_malloc under NVIDIA's libraries.
- [ ] NVIDIA's libraries in apps that [may make no machine code](jit.md).
- [ ] Laptops with two graphics cards.
- [ ] Draw an app on the other card. With an NVIDIA card and another GPU, derisk
      draws on the boot display, and nothing offloads apps.

### [Displays](derisk-session.md#monitors)

- [x] Drive every display of a card, and follow those plugged in or out.
- [x] Extend the desktop over several displays. Settings has a map of them.
- [ ] Use a display on another card. It stays dark.
- [ ] `losos-kms` choosing the card on a real PC with two. It takes the one that
      has a display on it, each time the login screen or a session starts
      (`nixos/modules/kms.nix`).

### [Drawing](rendering.md)

The processor and the card draw the desktop, and the processor alone where there
is no card with a 3D engine.

- [x] Apps that draw on a card, with QEMU's virtual 3D card.
- [x] The desktop drawn by the processor and that card, and by the processor
      alone without a 3D engine and after a crash.
- [ ] The work shared evenly beside a fast card. Only the processor draws text
      and widgets, which took it 71 % to 100 % of the time in a virtual machine.
- [ ] The desktop and its apps on a real card.
- [ ] An app kept off the card staying off it with NVIDIA's own OpenGL, and so
      the desktop's own windows.
- [ ] An X11 app under derisk's compositor. xwayland-satellite has served one
      under headless weston.

### Wi-Fi, Bluetooth and power modes

- [x] Settings has all three.
- [x] Add the account of first-boot setup to the `networkmanager` group, which
      may change networks.
- [ ] Add an older account to it. Its Network page says what is missing until an
      administrator runs
      `losos-admin-call call losos-account administrator <user> < /dev/null`, or
      `standard` for someone who isn't one.
- [ ] Pair a Bluetooth device that needs a passkey typed or compared. The page
      pairs without asking.
- [ ] The three pages with a real adapter, and with `power-profiles-daemon` on
      hardware. The palette's Power Mode rows ran with the daemon's placeholder
      driver, which has no Performance profile.

### [Notch](notch.md)

- [ ] Look up the notch on a real laptop that has one.
- [ ] Know every model. It was tried with the names of nine laptops, and missed
      the notch of one.

### [Battery](battery.md)

- [ ] `powertop --auto-tune`, the ASPM changes and their undo on real hardware.
- [ ] The undervolts of Intel, Ryzen and AMD GPUs on real hardware. The offsets
      are guesses small enough to be safe on most chips, and a CPU that locks
      the interface is only logged.
- [ ] A page in Settings. The options live in the configuration.
- [ ] Keep lockdown on. It is off by default for the Intel undervolt's sake.

### Security report and factory reset

- [x] Both on the **System** page of Settings, in place of gnome-control-center.
- [ ] Factory reset on a BIOS PC. systemd's reset request needs UEFI.
- [ ] Both on real hardware.

### [Peripherals](peripherals.md)

- [x] The router, the USB machines and a receiving machine in VMs, nested in
      QEMU, with controllers handed over through its emulated IOMMU
      (`nixos/tests/peripherals.nix`).
- [ ] The same with real USB controllers and a real Bluetooth radio.
- [x] Pair and connect Bluetooth headphones in sys-bluetooth.
- [ ] Their sound. sys-bluetooth has no PipeWire and no path to the host for it.
- [x] Cameras in the host's apps, at 1280x720.
- [ ] Other sizes of a camera's picture.
- [ ] A camera's microphone. Nothing carries its sound out of its machine.
- [ ] Scan with a printer's scanner.
- [ ] Print on a printer that has no Gutenprint or CUPS driver and speaks
      neither IPP over USB, PostScript nor PCL. It gets no queue.
- [ ] Pass only key and pointer events from a USB machine, as Qubes's input
      proxy does. A keyboard or mouse there reaches the host over USB/IP, so the
      host parses its HID descriptors.
- [ ] A Bluetooth radio on UART or SDIO, as in some tablets. It stays on the
      host, and Settings doesn't see it.

## Machines

### [The guest template](hypervisor.md#the-guest-template)

- [x] Boot the whole template, grow its disk to its creation size, and bring an
      app's window to the host, in the `machines` test.
- [ ] See a machine's window on the desktop of an installed system.
- [ ] Share the host's store over virtiofs. The template is a second NixOS in
      `/usr` with its own copies of store paths that the host also has, such as
      Mesa and the fonts, and they take room from the 16 GiB `/usr` slot.
- [ ] Enlarge the disk of a machine that exists.
- [ ] Portal dialogs through the [portal machine](portal-machine.md) with a real
      app.

### [Labels on the network](hypervisor.md#labels-on-the-network)

- [x] Filter machines on `virbr0` by their label.
- [ ] Filter a machine that was given another network.
- [ ] Keep a red machine from a PC with a public address.
- [ ] Apply a new label at once. It waits for the machine's next start.

### [Flatpak apps](flatpak-apps.md)

- [x] Move the menus that LibreWolf, Firefox and Thunderbird
      [hide behind Alt](flatpak-apps.md#menus-hidden-behind-alt) to the top bar,
      from their first start on.
- [ ] The same for Electron apps. Electron publishes its menus only on X11.
- [ ] The same for GTK 3 apps that hide a menu bar of their own. GTK publishes
      only the menus an app hands to it.
- [ ] Run the X server and waypipe of an X11 app inside Flatpak's sandbox.

### [Containers for downloaded files](app-machines.md)

- [ ] Use one for derisk's own apps when they open a downloaded file.
- [ ] Let an app in one
      [find devices](flatpak-apps.md#finding-devices-on-the-network) on the
      local network by itself.
- [ ] Draw on a real AMD, Intel or NVIDIA card. The tests have none.
- [ ] Hand windows to the desktop without a copy, so that games run as fast as
      without a machine.
- [ ] Decode video on the card.
- [ ] Screen sharing and the camera. An open file cannot cross into a machine.
- [ ] Move the apps of someone who isn't an administrator out of the old Flatpak
      machine. They would get an unexpected password dialog, so nothing does it
      by itself.

### [Folders for Flatpak apps](flatpak-folders.md)

- [x] Ask for a folder, with the GTK portal backend and through the portal
      machine in a VM test.
- [ ] The same on a real PC.
- [ ] Let an app hand a file from such a folder to a portal.
- [ ] Ask for the screen, the graphics card, the network and PulseAudio.

### [The terminal's container](terminal-container.md)

- [ ] Draw windows on the card.
- [ ] Sound.
- [ ] Drives and memory cards.
- [ ] Folders made after it started, without starting it again.

### [Packages](packages.md)

- [ ] Hand a package to a real macOS or iOS through the portal.
- [ ] Open an Android app in several files (`.xapk`, `.apks`, `.apkm`). The
      Store installs such apps.
- [ ] Packages for PureDarwin.
- [ ] Let an app in [a container](app-machines.md) ask. An open file cannot
      cross into a machine.

### [Machines from an installer CD](hypervisor.md#machines-from-an-installer-cd)

- [ ] Install Windows with the Windows tools CD. Its answer file, drivers and
      first sign-in have only been read.
- [ ] Run the Linux tools CD's `setup.sh` in a distribution.
- [ ] Use the desktop's window with a machine's own screen for a real installer.

### [The network machine](network-machine.md)

- [x] The fallback for a PC without an IOMMU, in a VM test.
- [ ] Hand a network card over with VFIO on a real PC. It has only run in QEMU.
- [ ] IPv6. sys-net and the edge tunnel forward IPv4 only.
- [ ] The keyboard's Wi-Fi and airplane keys. They reach the host's rfkill, not
      the machine's. The switch in Settings works.
- [ ] Keep the saved networks in sys-net without an IOMMU. The host's
      NetworkManager keeps them.
- [ ] A row for the edge exit in Settings. It has a command, `losos-edge`.
- [ ] Check a gateway's passport. An edge on the network is a gateway on its own
      word, though only ever the way to the official edges it lists, never the
      exit.

### [VPN](vpn.md)

- [ ] A row in Settings. It has a command, `losos-vpn`.
- [ ] Tell the host whether the tunnel is up. It learns only whether sys-vpn
      runs.
- [ ] A provider's endpoint given by name in schizo mode, as Windscribe's files
      have it. sys-vpn would ask Tor for the name, and Tor goes out through
      sys-vpn.

### [The files machine](files-machine.md)

- [ ] A page for network shares in Settings or Files. They have a command,
      `losos-shares`.
- [ ] Try WebDAV against a server.
- [x] Open an encrypted drive with a password or a recovery key.
- [ ] Open one that needs a TPM, a smart card or a key file, or that has LVM
      inside.
- [ ] Keep `sftp-server` inside the volume it serves. Only the host can ask for
      a volume.

### [Schizo mode](schizo-mode.md)

- [ ] Follow a company's box. The code that asks the box is there
      (`src/losos-login-bridge/src/schizo.rs`), but nothing runs it. Before
      anything does, it has to leave alone a mode the person turned on
      themselves, which today it would turn off.

### [A company's computers](company.md)

- [ ] Lock a computer out of a removed person's account away from the office. It
      learns of it only when it next sees the office network.
- [ ] Take Mesh CI jobs away from the office network.
- [ ] A page in Settings for joining.
- [ ] Log in to an account whose only second factor is a passkey.

### [The portal machine](portal-machine.md)

- [x] Start it with the PC, and hand it the person's folders when they sign in.
- [ ] See on a PC with KVM how soon it is up, and how much memory it holds after
      a day. Every test emulates it.
- [ ] Attach its dialogs to the app's window, which is on another machine's
      display. They open as windows of their own.
- [ ] Keep write-back permissions after the host restarts. Without them, saving
      a copy a machine got earlier changes only the copy.
- [ ] Bring an empty folder and links from a picked folder back to the host. It
      syncs file by file.
- [ ] Bring the host's later changes in a picked folder to the machine.
- [ ] Hear a machine's app that asks to keep the screen on.
- [ ] A backend for every portal. [Portal backends](portal-backends.md#gaps)
      lists each gap.

### [LosOS boxes](losos-boxes.md)

- [x] Make the machine for them by itself, at the first start.
- [x] Unlock its keyring without a question, with a password the host keeps.
- [ ] Route an app's own port on a box. Other machines' connections go through
      it only on ports 80 and 443, by name.
- [ ] Stop a machine that knows a box's address from going around it.
- [ ] Meet a real box on a real network. The `machines` test has a stand-in, and
      `nixos/tests/losos-box.nix` finds a real box from a desktop with no
      machine.
- [ ] Backups and other machines' connections away from home. Only `losos`, the
      palette's search and LosOS Cloud's link reach a box there, through its
      edge.

### [The LosOS app](losos-boxes.md#the-losos-app)

- [ ] Go on syncing without a window. Version 0.9.1 ends with its window. The
      release after it has an icon in the top bar.

### [Backups to a LosOS box](backup.md)

- [x] Back up to a stand-in and to a real box, in the test.
- [ ] Keep old versions of repositories. LosOS cloud keeps old versions and the
      trash, but LosOS Repos keeps only each branch's latest state, and only the
      configs repository has history.
- [ ] Remove a repository from the box when it was deleted at home.
- [ ] Back up to a box with HTTPS turned off (`losos.tls.enable`).
- [ ] Start a stopped LosOS boxes machine in a run that isn't an
      administrator's.
- [ ] Sign in to an older box without a password, and keep repositories as
      repositories there without a LosOS Repos token. They go to LosOS cloud as
      files.

### [The gaming machine](gaming-machine.md)

It needs a second graphics card.

- [x] Define the machine and its boot unit, in a VM test with no card to move.
- [ ] Run it with a real card.
- [ ] Hand over the only card of a PC and take it back.
- [ ] A page in Settings. Until then, use `losos-gaming` and
      `losos-system start losos-gaming-reserve@<address>`.
- [ ] Replace QEMU's names on disks and other devices, which some anti-cheats
      look for.

### [The Fortnite machine](games-machine.md#the-fortnite-machine)

- [x] The machines' keeper takes its definition, in a VM test.
- [ ] Boot its provisioning script. It is checked only for shell syntax and for
      package names that exist in Ubuntu 26.04.
- [ ] Start it against Epic's anti-cheat. Whether Easy Anti-Cheat Linux v2
      accepts an emulated TPM and IOMMU is not known.
- [ ] Follow Ubuntu's images by itself. It is pinned to a dated one, and a new
      one needs a new hash in `src/losos-gaming/src/linux.rs`.
- [ ] Show its picture on the desktop. Looking Glass needs its host program for
      Linux built, which Ubuntu does not package.

## Apps

### Typing Chinese, Japanese and Korean

- [x] Show the text everywhere.
- [x] Pass on what an input method types, in derisk's compositor.
- [ ] An input method in the image, which turns keys into those characters.

### [Danube](danube.md)

- [ ] Extensions that see requests through `webRequest`.
- [ ] Extensions that talk to native programs.
- [ ] Extensions that use cookies, context menus, history, bookmarks or the side
      panel.
- [ ] Resume a stopped download.
- [ ] Scroll a page with a finger. Its window takes a touch as the mouse.

### [Ad blocking and encrypted DNS](adblock.md)

- [x] A filter list's URL and element rules in Danube.
- [ ] The same in other apps. They get only blocked domains.
- [ ] Programs with their own DNS over HTTPS. They skip it.
- [x] Hide names from the network with
      [encrypted DNS](adblock.md#encrypted-dns).
- [ ] Hide them from the resolver too (Quad9 or Mullvad by default). Only Tor
      does.
- [ ] Pad queries (RFC 8467). Their sizes hint at the names.
- [ ] A TLS fingerprint like a browser's. It is rustls'.

### [Slovak eID](tokens.md#the-slovak-eid)

The eID klient runs in a machine, for slovensko.sk.

- [ ] Set up D.Signer, which is in the same download.
- [ ] Sign in with a real card through a machine.
- [ ] [Sign in to the computer](tokens.md#signing-in-with-the-eid) with a real
      card.
- [ ] A row for eID sign-in in Settings. `losos-eid-signin` sets it up.

### [The Agent](agent.md)

- [ ] Carry Claude Code, which is unfree in nixpkgs, and the Rust toolchain for
      previews. You install `claude` and `cargo` first.
- [ ] Follow changes on the host in the folder you picked. The Agent works on a
      copy until you pick the folder again.
- [ ] Nix in the machine. `nix_build` fails there.
- [ ] Open the Agent's files on the desktop, such as an artifact. Only web links
      do.
- [ ] Draw on the card.
- [ ] Show that the machine runs, and stop it. Today you close the Agent and
      wait ten minutes.

### File content search

- [x] Read plain text, PDFs, OpenDocument and Office Open XML.
- [ ] Read text in pictures and scanned PDFs, which needs OCR. They are found by
      name only.
- [ ] Read the old `.doc`, `.xls` and `.ppt`.
- [ ] Read past the first MiB of a file's text.

Hidden files and what `.gitignore` excludes are left out on purpose, unless
Settings names their folder.

### [Router](router.md)

- [ ] Open a document in a real Word.
- [ ] Hand a file to an app of Android, iOS or Apple's other systems.
- [x] Watch a document until its app ends, in Ubuntu and Fedora.
- [ ] The same in Windows outside your home, in macOS and in PureDarwin. Those
      systems don't tell when an app ends, so it is watched until you sign out.

### [Discs and archives](packages.md#discs-and-archives)

- [x] Hand a disc with an installer to a stand-in for Windows.
- [ ] Install from a real disc, such as Office's.
- [ ] Open a disc file without an installer, such as one with pictures.

### [Windows app support](windows-apps.md)

- [x] Set up Windows with KVM, to the point where `windows-app-server` answers
      from inside dockur's Windows, in `windows-install.yml`. That installs
      Microsoft's 90-day evaluation edition.
- [x] Open Windows' apps, on GitHub's own Windows
      ([the trial](guest-app-trial.md)).
- [ ] Set up Windows on a real PC.
- [ ] Encode H.264 on the card. The processor does it on every PC.
- [ ] USB passthrough.
- [ ] The pointer's shape. It is always the arrow.
- [ ] Pictures and files on the clipboard. Only text crosses.
- [ ] Menus in the global menu for apps that draw their own (browsers, Office,
      Store apps).
- [ ] Activate Windows. It runs as it does before a product key is entered.

### [Windows apps on the graphics card](windows-graphics.md)

- [x] Draw with Mesa's software driver in place of a card.
- [ ] Draw with a real card.
- [ ] Apps from the Store. They draw on the processor.
- [ ] A PC with NVIDIA's own driver, and whether it takes Windows' memory.

### [App windows](app-windows.md)

- [x] Run on GitHub's Macs, from scripts and from LosOS in a VM on them.
- [ ] Hand pictures to the compositor as GPU buffers. They go through shared
      memory.
- [ ] The pointer's shape. It is always the arrow.
- [ ] Pictures and files on the clipboard. Only text crosses.
- [ ] Drag and drop between the guest and this desktop.
- [ ] The guest's sound.
- [ ] Open a Mac package that was downloaded in another machine. Only this
      desktop hands packages to macOS.

### [macOS app support](macos-apps.md)

- [ ] Set up macOS. The project tests macOS only on Apple hardware, because
      Apple's licence allows it nowhere else, and CI's Macs run macOS already.
- [ ] Install a prebuilt app server. The installer inside macOS builds it with
      Rust and Apple's command line tools.
- [ ] Draw on the graphics card. That waits for a release of dockur/macos with
      Reims vGPU.

### [PureDarwin](macos-apps.md#puredarwin)

- [x] Run it emulated, with a software driver in place of a card.
- [ ] Run it with KVM.
- [ ] Run it on a real card.
- [ ] Hand its apps' pictures over without shared memory.
- [ ] Sound. It plays only while PureDarwin's own screen is open.
- [ ] End an app that has closed its last window. It goes on unseen, as a Mac
      keeps it running.
- [ ] Follow its releases by itself. A new one needs a new version and checksum
      in `nixos/pkgs/puredarwin.nix`, and its kernel extension checked against
      it.

### [iOS and Apple's other systems](apple-systems.md)

The project doesn't start them on hardware that Apple didn't make. Its tests
download and unpack iOS and watchOS, and run a program of our own the same way.

- [x] Download and unpack iOS, iPadOS, watchOS, tvOS and HomeView.
- [ ] Download and unpack macOS for Apple silicon.
- [ ] Start one of the systems. iDroid calls its macOS experimental.
- [ ] Draw Metal. The graphics host for tvOS, HomeView and macOS has only
      started with lavapipe, for a program that draws without Metal.
- [ ] Sound, the camera and the battery's level.
- [ ] Files and the clipboard between it and this desktop.
- [ ] Apps in windows of their own.
- [ ] Follow Apple's releases by itself. A new one needs new addresses and sizes
      in `src/apple-systems/src/firmware.rs`.

### [Ubuntu and Fedora](linux-apps.md)

- [x] Set both up with KVM and open apps in them, in the
      [weekly trial](linux-app-trial.md).
- [ ] Draw on a graphics card.
- [ ] An app's notifications, its tray icon and the links it opens. They stay in
      the machine.
- [ ] Your language. Apps are in English until you install yours there.
- [ ] The camera.
- [ ] AppImages and Snap packages from Files.
- [ ] Ubuntu's and Fedora's apps in the Store.

### [arm64 macOS](macos-arm64.md)

- [ ] Build `qemu-vmapple` and Reims for the image. Stock QEMU has no `vmapple`
      machine.
- [ ] Boot macOS on the old port.
- [ ] Start it from derisk.

### [Android app support](android-apps.md)

- [x] Boot its Pixel and open an app's display in CI with KVM, drawing with
      Mesa's llvmpipe.
- [ ] Draw with a real GPU. Vulkan through gfxstream is only on with one
      ([The GPU](android-apps.md#the-gpu)).
- [ ] Google Play without signing in to a Google account on the Pixel first.
- [ ] The camera.
- [ ] USB passthrough.
- [ ] A label's colour on its windows. They come from scrcpy on the desktop, not
      from a machine.

### [Focus mode](focus-mode.md)

- [x] Pause background work.
- [x] Hide the desktop's bar and dock when a program asks for the full screen.
- [x] Pause background work while any app fills the screen.
- [ ] Notice that in a window of a real Windows or macOS guest. It was only
      compiled for them.

### [Desktop reports](reporting.md)

- [x] Report a window that misses the ping a click or key sends.
- [ ] Notice a hung window that nobody touches.
- [x] Report an action in Settings that never finished: Bluetooth pairing, a
      backup and a factory reset request.
- [ ] Report other actions, and those of other apps.
- [ ] Report when derisk itself crashes.

### derisk's portal

- [x] Share a window alone. Nothing that covers it is shared.
- [ ] Share the screen without a copy in shared memory. The compositor hands out
      GPU buffers only when a card draws the desktop, and the processor does.
- [x] Pick a colour or an area in a derisk session. Done in an installed OS, and
      the `portal-picker` test picks an area.
- [ ] Pick from the live screen. The pickers show a frozen screenshot.
- [ ] Popup grabs, which the compositor ignores
      ([What is missing](derisk.md#what-is-missing)).
- [ ] Set the lock screen's picture from an app in a derisk session. It was tried
      under X11.
