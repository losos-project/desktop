# Secure Boot

A release signed with LosOS's key starts on a PC with Secure Boot on. The
firmware keeps the keys it came with. Once, at the first boot with Secure
Boot on, someone at the machine adds LosOS's certificate to the machine's
list of owner keys, the MOK list. After that, the firmware and shim start
nothing that key did not sign.

```
UEFI  firmware (Microsoft's keys) -> ESP: shim, signed by Microsoft
        -> Limine, signed with LosOS's key, checked against the MOK list
        -> the UKI, signed with LosOS's key, checked by shim the same way
        -> systemd-stub -> the kernel and initrd inside the UKI
```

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
stands, and `losos-secure-boot-cancel.service` takes a request back. Behind
both is `mokutil`, run by `losos-secure-boot-enroll.service` so that polkit
asks an administrator first. The code only shows that someone at the
keyboard agreed, so any user on the machine may read it.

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
| `EFI/BOOT/BOOTX64.EFI` (`BOOTAA64.EFI` on arm64) | shim, at the path firmware starts with no boot entry |
| `EFI/BOOT/grubx64.efi` | Limine, signed with LosOS's key, which shim starts. The name stays `grub`, because that is the file shim loads |
| `EFI/BOOT/mmx64.efi` | MokManager, which shim starts when Limine fails its check |
| `EFI/losos/shimx64.efi`, `grubx64.efi`, `mmx64.efi` | the same three, for a firmware entry of LosOS's own |
| `ENROLL_THIS_KEY_IN_MOKMANAGER.cer` | LosOS's certificate, in the DER form MokManager reads |

`losos-limine-update` writes them at the first boot of each version, as it
writes Limine. It also puts shim in front of the Limine, GRUB or systemd-boot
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

- The x86_64 shim is signed by Microsoft's UEFI CA 2011 and its 2023
  successor, so firmware trusting either starts it.
- The arm64 shim is signed by the 2023 CA alone. An arm64 PC whose firmware
  trusts only the 2011 CA does not start it.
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
limine.losos,1,LosOS Desktop,limine,<limine version>,https://github.com/losos-project/desktop
```

`limine.losos` is LosOS's own generation. Shim's revocation list does not
name `limine`, so generation 1 is not refused. Raising `limine.losos` is
how a later LosOS build would retire this one without retiring every
Limine. The signature is over the program with that section in it.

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

## The key

Signing is off for now: `nixos/keys/secure-boot.crt` is not committed, so
every image is unsigned and starts only with Secure Boot off. It was taken
out because the committed certificate did not belong to the
`SECURE_BOOT_KEY` secret, and every signing build failed. To turn signing
back on, make a new pair as below and commit its certificate.

The certificate is committed at `nixos/keys/secure-boot.crt`, as the
[update key's](binary-cache.md) public half is, so a change to it shows in
review. The private key is never in the repository or the Nix store, which
anyone can read and the binary cache publishes. CI has it as the repository
secret `SECURE_BOOT_KEY`, and each build job writes it to a file only the
build users can read and points `LOSOS_SECURE_BOOT_KEY` at it. Only the
repository's owner can set that secret.

To make the pair, once, on a machine you trust:

```sh
(umask 077; mkdir -p ~/secrets/losos-secure-boot)
openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 36500 \
  -subj "/CN=LosOS Desktop Secure Boot/" \
  -keyout ~/secrets/losos-secure-boot/secure-boot.key \
  -out nixos/keys/secure-boot.crt
gh secret set SECURE_BOOT_KEY < ~/secrets/losos-secure-boot/secure-boot.key
```

The key goes outside the checkout so that no `git add` can pick it up, and
`.gitignore` refuses `*.key` as well. Keep a copy offline, and commit
`nixos/keys/secure-boot.crt`. A secret with no committed
certificate signs nothing, and CI says so in a notice. A committed
certificate with no secret fails CI's builds outside a pull request, because
those releases would ask people to enroll a key nothing was signed with.

The signing steps (`sign` in `nixos/modules/shim.nix`) are the only builds
that read the key. Each one reads it with no sandbox around it, checks that
it belongs to the certificate, and signs one file, Limine or a UKI. So a
builder that signs needs `sandbox = relaxed` in `nix.conf` and the key
readable by the `nixbld` group, and the flake needs `--impure` to see the
variable:

```sh
LOSOS_SECURE_BOOT_KEY=/var/lib/losos-secure-boot/key.pem nix build --impure
```

Every other build stays sandboxed. Putting the key in `extra-sandbox-paths`
instead would show it to every build, fetchers with network access included.

> [!CAUTION]
> Anyone with the private key can make boot code that every PC which
> enrolled the certificate starts. Losing it means the next release has to be
> signed with a new key, and every PC has to enroll that one.

## While Secure Boot is on

- systemd-stub uses only the command line built into the UKI, and ignores
  any it is given.
- The kernel's lockdown and module signing are as
  [kernel hardening](kernel-hardening.md) describes, on every boot: each one
  carries the command line built into the UKI, or on a BIOS the one cut from
  it beside it.
- Limine's menu editor stays on (`editor_enabled: yes` in the menu
  [`losos-limine-menu`](boot-loaders.md#the-menu) writes). Whether Limine
  refuses an unsigned kernel started from an edited entry while Secure Boot
  is on has not been checked for LosOS yet.

## Tested

`checks.x86_64-linux.secure-boot` boots the image with OVMF's Microsoft
keys, Secure Boot on and a test key in the MOK list. It checks that the
firmware reports Secure Boot on, that the kernel loaded the test
certificate from the MOK list, that `LoaderInfo` names Limine, that `/usr`
is under dm-verity, and that the security report passes its Secure Boot
check. The other boot tests use the same signed layout with Secure Boot off,
so `boot` also checks that an update puts shim, Limine and MokManager in
place of an older boot loader.

`checks.x86_64-linux.installer-secure-boot` does the same for the installer
ISO, signed with the test key: shim, the signed Limine and the signed
installer UKI under that firmware, the key already in the MOK list. Its
medium carries empty stand-ins for the release and the Try disk. The same
firmware refuses an ISO with no signature at the boot-entry stage
("Access Denied"), which [the installer page](installer.md#starting-the-iso-in-virt-manager)
says how to avoid.

MokManager's enrollment was walked through by hand under QEMU with the same
firmware and no key enrolled, while LosOS still booted with GRUB. shim
refused GRUB, MokManager enrolled `ENROLL_THIS_KEY_IN_MOKMANAGER.cer` from
the ESP, and after the reboot GRUB started its menu and the kernel reported
Secure Boot on. The screenshots above are from that run, and the shim and
MokManager screens they show have not changed. The walk-through has not been
repeated with Limine.
