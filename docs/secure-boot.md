# Secure Boot

A release signed with LosOS's key starts on a PC with Secure Boot on. The
firmware keeps the keys it came with. Once, at the first boot with Secure
Boot on, someone at the machine adds LosOS's certificate to the machine's
list of owner keys, the MOK list. After that, every program from the
firmware to the kernel has to be signed by a key the machine trusts: LosOS's,
or [one it trusted before](#where-shim-comes-from).

```
UEFI  firmware (Microsoft's keys) -> ESP: shim, signed by Microsoft
        -> Limine, signed with LosOS's key, checked against the MOK list
        -> the UKI, signed with LosOS's key, checked by shim the same way
        -> systemd-stub -> the kernel and initrd inside the UKI
```

On an installed system the signature reaches the programs too: the UKI's
command line holds the dm-verity root hash of `/usr`, so a changed `/usr` does
not start. On the [installer ISO](installer.md) it ends at the kernel and
initrd. The initrd finds the medium by its volume label and mounts the
installer's programs from a squashfs on it, and nothing checks that file. A
stick someone has altered, or a second one with the same label, can run other
programs under the signed kernel, and Secure Boot still reports as on. Write
the ISO yourself, check it against the release's signed `SHA256SUMS` first,
and leave other sticks out while it starts.

Settings' [security report](security-report.md) counts Secure Boot as passed
once the firmware says it is on. A BIOS boot has no Secure Boot, and the
[boot loader](boot-loaders.md) page describes everything that is the same
with or without it.

## Turning it on from Settings

On an installed LosOS that started with Secure Boot off, Settings, System,
Secure Boot sets it up:

1. Choose **Set up Secure Boot** and authenticate as an administrator.
   Settings asks shim to enroll LosOS's key at the next start, and shows an
   eight-digit code.
2. Restart. MokManager shows "Press any key to perform MOK management" and
   waits. Press a key.
3. Choose **Enroll MOK**, then **Continue**, then **Yes**.
4. Type the code from Settings and press Enter, then choose **Reboot**.
5. Turn Secure Boot on in the firmware's settings. Settings offers to
   restart into them.

This never shows shim's "Security Violation" screen, because the key is
enrolled before Secure Boot is on. `losos-secure-boot` prints where it
stands, `losos-secure-boot enroll` makes the request and
`losos-secure-boot cancel` takes it back. Both start a unit that runs
`mokutil`, through `losos-system`, so polkit asks an administrator first. The code
only shows that someone at the keyboard agreed, so any user on the machine may
read it.

## Enrolling LosOS's key

The first time a PC with Secure Boot on starts LosOS without the key
enrolled, from an installed disk or from the [installer
ISO](installer.md), shim cannot check Limine yet and says so:

1. "Verification failed: (0x1A) Security Violation" shows. Press Enter.
2. "Shim UEFI key management" shows for ten seconds. Press any key before it
   is gone. If it goes, the PC restarts and shows it again.
3. Choose **Enroll key from disk**.

   ![MokManager's "Perform MOK management" menu: Continue boot, Enroll key from disk, Enroll hash from disk](images/secure-boot-mokmanager.png)

4. Choose the ESP, the volume LosOS boots from. Its top level lists
   `ENROLL_THIS_KEY_IN_MOKMANAGER.cer`. Choose it.

   ![MokManager's "Select Key" screen listing EFI/ and ENROLL_THIS_KEY_IN_MOKMANAGER.cer](images/secure-boot-select-key.png)

5. Choose **Continue**, then **Yes** to enroll the key, then **Reboot**.

Limine's menu shows next, and LosOS starts. The key stays in the firmware's
memory, so the installed system starts too if the key was enrolled from the
installer, and every later update starts without asking again.

> [!WARNING]
> Enroll a certificate only from a LosOS medium you trust. MokManager trusts
> whatever certificate is chosen, and a certificate from someone else lets
> their boot code start on this PC as LosOS's does.

To check, `od -An -tu1 -j4 -N1
/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c`
prints `1` with Secure Boot on, and `journalctl -k -b | grep "LosOS Desktop
Secure Boot"` shows the kernel loading LosOS's certificate from the MOK list.

## What is on the ESP

`nixos/modules/shim.nix` lays it out, and the image, the installer ISO and
[every update](releases.md) put the same files there:

| File | What it is |
| --- | --- |
| `EFI/BOOT/BOOTX64.EFI` | shim, at the path firmware starts with no boot entry |
| `EFI/BOOT/grubx64.efi` | Limine, signed with LosOS's key, which shim starts. The name stays `grub`, because that is the file shim loads |
| `EFI/BOOT/mmx64.efi` | MokManager, which shim starts when Limine fails its check |
| `EFI/losos/shimx64.efi`, `grubx64.efi`, `mmx64.efi` | the same three, for a firmware entry of LosOS's own |
| `ENROLL_THIS_KEY_IN_MOKMANAGER.cer` | LosOS's certificate, in the DER form MokManager reads |

CI signs a release once it is built, when `/usr` is already sealed, so the
Limine in `/usr` is unsigned. The signed one is a file of the release,
`losos-desktop_<v>_limine.efi`, which sysupdate puts in `EFI/losos` with the
UKI. The installer and `losos-limine-update` start the PC from that one, and
`losos-limine-update` never replaces a signed Limine with an unsigned one.

`losos-limine-update` writes these files at the first boot of each version. It also puts shim in front of the Limine, GRUB or systemd-boot
an older install left at the removable-media path. A disk installed before signed
releases gets shim and the certificate with its first signed update, and
keeps starting with Secure Boot off until someone turns it on and enrolls
the key.

Without a key, as in a build from a fork or on a machine that has none, the
ESP holds Limine alone at `EFI/BOOT/BOOTX64.EFI`, unsigned. Such an image
starts only with Secure Boot off. With it on, the firmware refuses Limine and
finds nothing else to start:

![OVMF's boot screen: "failed to load Boot0002 ... Access Denied -- rejected probably by Secure Boot", then "No bootable option or device was found"](images/secure-boot-refused.png)

## Where shim comes from

Only Microsoft can sign a shim that firmware trusts, and it signs a
distribution's shim only after the build passes
[shim-review](https://github.com/rhboot/shim-review). LosOS has not been
through that review, so it ships Fedora's signed shim 16.1, pinned by hash
from Fedora's build system (`nixos/pkgs/shim-signed.nix`). shim and
MokManager are copied out of Fedora's package unchanged, since changing a
byte would break Microsoft's signature.

- The shim is signed by Microsoft's UEFI CA 2011 and its 2023
  successor, so firmware trusting either starts it.
- shim carries Fedora's certificate as well as the MOK list, so on a
  machine that trusts Microsoft's third-party CA it also starts Fedora's own
  GRUB and kernels. That machine already starts any distribution's shim, so
  this adds nothing it did not already trust.

shim refuses a boot loader whose SBAT generation is older than its
revocation list, and refuses a second stage with no `.sbat` section at all.
Limine 12's EFI program ships without one. `nixos/modules/limine-efi.nix`
adds the section before the program is signed, after the image's own
sections so it does not cover them:

```
sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md
limine,1,Limine,limine,<limine version>,https://github.com/limine-bootloader/limine
limine.losos,2,LosOS Desktop,limine,<limine version>,https://github.com/losos-project/desktop
```

`limine.losos` is LosOS's own generation. Generation 2 is the
first that keeps to Secure Boot by itself, see [below](#while-secure-boot-is-on).
The signature is over the program with that section in it. A UKI has a line of
LosOS's too, `losos,1`, from `nixos/modules/uki-sbat.nix`.

shim is BSD-licensed, and redistributing it in binary form needs this
notice:

```
Copyright 2012 Red Hat, Inc <mjg@redhat.com>

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the
distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT,
INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED
OF THE POSSIBILITY OF SUCH DAMAGE.

Significant portions of this code are derived from Tianocore
(http://tianocore.sf.net) and are Copyright 2009-2012 Intel
Corporation.
```

### Old boot loaders are refused

A signature never ends, so a generation 1 Limine, which starts kernels nobody
signed, would pass shim for good. Someone at the PC could put it back from a
release of before 25 December 2026. So with Secure Boot on, Limine writes
`limine.losos,2` into `SbatLevel`, shim's revocation list in the firmware
(`nixos/patches/limine-retire-old.patch`). Only a program that runs before the
OS can write there. From the next start on, shim stops a generation 1 Limine with
"Security Violation".

- Every release can still be gone back to: the menu's older entry is started
  by the Limine on the ESP, and `losos-limine-update` never puts an older one
  there.
- A PC that has started a newer LosOS or its installer once refuses installer
  sticks, and other disks with LosOS, whose Limine is from before 25 December.
  Write the stick again from a current release.
- shim empties the list at a start with Secure Boot off. To start such a stick
  anyway, turn Secure Boot off once. The next start of a current LosOS with
  Secure Boot on writes the list again.

UKIs carry their generation so that a later release can refuse today's the same
way, if one turns out to have a hole. None is refused now. To retire a
generation, raise it where it is written and have the patch write the new one,
but only in a release after every version a PC may fall back to has it.
The OS sees shim's copy of the list in
`/sys/firmware/efi/efivars/SbatLevelRT-605dab50-e046-4300-abb6-3dd810dd8b23`.

## The key

The certificate is committed at `nixos/keys/secure-boot.crt`, as the
[update key's](binary-cache.md) public half is, so a change to it shows in
review. The private key never enters the repository, a Nix build, or the Nix
store. CI holds it in the `secure-boot` GitHub Environment as
`SECURE_BOOT_KEY` (restricted to `main` and release tags, never pull
requests), and signs release UKIs, installer ISOs, and disk images **after**
`nix build` using `losos-desktop-sign`.

To make a keypair once, on a machine you trust (outside any checkout):

```sh
bun docs/provisioning/secure-boot/keygen.ts ~/losos-desktop-secure-boot --upload
cp ~/losos-desktop-secure-boot/losos-desktop-secure-boot.crt nixos/keys/secure-boot.crt
```

See `docs/provisioning/secure-boot/README.md` for the full ceremony and
environment setup. To sign or verify an artifact locally after `nix build`:

```sh
nix run .#losos-desktop-sign -- sign-iso --key ~/losos-desktop-secure-boot/losos-desktop-secure-boot.key \
  --cert nixos/keys/secure-boot.crt ./losos-desktop-installer.iso
nix run .#losos-desktop-sign -- verify --cert nixos/keys/secure-boot.crt ./losos-desktop-installer.iso
```

> [!CAUTION]
> Anyone with the private key can make boot code that every PC which
> enrolled the certificate starts. Losing it means the next release has to be
> signed with a new key, and every PC has to enroll that one.
## While Secure Boot is on

- systemd-stub uses only a command line built into the UKI, and ignores
  any it is given. The UKI has two under its one signature, and the menu chooses
  between them by number: the normal one and [schizo
  mode](schizo-mode.md#the-kernel)'s.
- The kernel's lockdown and module signing are as
  [kernel hardening](kernel-hardening.md) describes, on every boot: each one
  carries the command line built into the UKI, or on a BIOS the one cut from
  it beside it.
- Limine starts EFI programs only, which the firmware and shim check: a UKI,
  or Windows. It refuses an entry with any other protocol, because a kernel
  Limine loads by itself is checked by nobody. Its menu has no editor, even
  though the [menu file](boot-loaders.md#the-menu) asks for one.

Limine by itself does this only once the hash of `limine.conf` is written into
its program, and takes Secure Boot as off until then. LosOS cannot write that
hash. `losos-limine-menu` rewrites the menu at every boot and shutdown, a new
hash would need a new signature, and the key is not on the machine. So
`nixos/patches/limine-secure-boot.patch` changes Limine to keep to Secure Boot
without the hash, and to refuse those protocols even where the menu gives a
kernel's hash, since anyone who can write to the ESP can write that too.
`limine.conf` itself is still unsigned: it can be changed to start another
signed program, an earlier release's UKI among them, or none. The OS says so
once an older version than the newest that has run here
[is started](releases.md#knowing-that-a-release-is-the-newest). Anyone who can
turn Secure Boot off in the firmware's settings needs none of this, so set a
firmware password if others can get at the PC.

## Tested

`checks.x86_64-linux.secure-boot` signs the built image with a test key, as
CI signs a release, and boots it twice with OVMF's Microsoft keys, Secure
Boot on and that key in the MOK list. It checks that the
firmware reports Secure Boot on, that the kernel loaded the test
certificate from the MOK list, that `LoaderInfo` names Limine, that `/usr`
is under dm-verity, and that the security report passes its Secure Boot
check. Then it writes a menu whose first entry is the unsigned kernel beside
the UKI, hash and all, and checks that Limine refuses it, offers no editor
and still starts the UKI. At the end it puts a Limine signed as generation 1
on the ESP, which shim has to refuse by then.
The other boot tests use the same layout, unsigned, with Secure Boot off,
so `boot` also checks that an update puts shim, Limine and MokManager in
place of an older boot loader.

`checks.x86_64-linux.installer-secure-boot` does the same for the installer
ISO, signed with the test key: shim, the signed Limine and the signed
installer UKI under that firmware, the key already in the MOK list. Its
medium carries an empty stand-in for the release. The same firmware refuses
an ISO with no signature at the boot-entry stage ("Access Denied"), which
[the installer page](installer.md#starting-the-iso-in-virt-manager) says how
to avoid.

MokManager's enrollment was walked through by hand under QEMU with the same
firmware and no key enrolled, while LosOS still booted with GRUB. shim
refused GRUB, MokManager enrolled `ENROLL_THIS_KEY_IN_MOKMANAGER.cer` from
the ESP, and after the reboot GRUB started its menu and the kernel reported
Secure Boot on. The screenshots above are from that run, and the shim and
MokManager screens they show have not changed. The walk-through has not been
repeated with Limine.
