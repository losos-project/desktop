# Kernel hardening

`nixos/modules/kernel-hardening.nix` turns on three of the kernel's own
defences in every image: signed modules, a strict IOMMU, and locked-down BPF.
It does so through the hardening module of
[losos-project/common](https://github.com/losos-project/common), which LosOS
uses too, and takes only these parts of it.
It can also turn on lockdown, which is off by default so that
[saving power on battery](battery.md) can undervolt the CPU. The
[security report](security-report.md) checks each of them.

| Defence | Where it is set | What the report reads |
|---|---|---|
| Lockdown, integrity mode (off by default) | `losos.kernel.lockdown`, on the kernel's command line | `/sys/kernel/security/lockdown` says `[integrity]` |
| Module signatures | nixpkgs' build signs, the command line enforces | `/sys/module/module/parameters/sig_enforce` is `Y` |
| IOMMU, strict | the kernel's command line | `/sys/class/iommu` lists the machine's IOMMUs |
| No DMA before the IOMMU is on | the kernel's command line | not checked |
| Unprivileged BPF off | `kernel.unprivileged_bpf_disabled = 1` | the sysctl |
| BPF JIT hardening | `net.core.bpf_jit_harden = 2` | the sysctl |

## Lockdown

Lockdown is **off by default**. CPU undervolting on battery writes a
model-specific register, which lockdown refuses, so the image boots with
`losos.kernel.lockdown = "none"` and the security report lists kernel lockdown
as not enabled. Module signatures are enforced either way. A build that wants
the protection back sets `losos.kernel.lockdown = "integrity"` and gives up
Intel CPU undervolting. The rest of this section is what that mode does.
A Secure Boot machine's firmware may ask for lockdown on its own, and then
CPU undervolting is refused there. [Battery](battery.md) says what happens.

Lockdown keeps even root from changing the running kernel. In integrity mode
the kernel refuses `/dev/mem` and `/dev/port`, an unsigned `kexec`, writes to
model-specific registers and raw PCI configuration space, custom ACPI tables,
and any kernel module that does not carry a valid signature. Without that
last rule the rest would not hold. A module is kernel code, so if root could
load any module, it could switch lockdown off again.

nixpkgs builds its kernel with the lockdown LSM and module signatures but
enforces neither. The image enforces both on the kernel's command line, so
the kernel itself is nixpkgs' own, from cache.nixos.org, and so is every
package built against it. What this project builds is only a second link of
that kernel with the system's module certificates in it, below.

nixpkgs signs each module with kmodigest as it is installed. kmodigest makes
every module a certificate of its own from the module's contents, so the
same build always gives the same signatures, and a module built later as a
separate package, such as NVIDIA's open module in `nvidia.nix`, is signed the
same way as the kernel's own. The kernel trusts those certificates only once
they are inside its image. nixpkgs' kernel build leaves room for them and
adds none, so `kernel-hardening.nix` links the compiled kernel into a second
image with the certificates of the system's whole module tree in it, which
takes under a minute. The UKI and the VM tests both boot that image. The plain build would load no module at all.

With the option set, the command line asks for integrity mode with
`lockdown=integrity`; it always asks for enforcement with
`module.sig_enforce=1`, and both hold on the way in.
`lockdown=` is an early parameter, so the kernel locks down before anything
boots. Nothing can lower it afterwards: a write to
`/sys/kernel/security/lockdown` can only raise the mode, and the parameter
itself takes `integrity` or `confidentiality` and nothing else, so there is
no word a boot loader could add to undo it. `sig_enforce` is an enable-only
switch: once on, nothing turns it off. And the command line is built into
the UKI, which Limine's menu entries start without arguments ([Boot
loader](boot-loaders.md#the-menu)), so the menu as written puts no other one
in its place. With Secure Boot off its editor can, as Not done below says.
Confidentiality mode would also stop root from reading
kernel memory through perf, kprobes, tracefs and BPF. That takes profilers
and tracing away from anyone developing on the machine, and the gain only
matters once root is the attacker and the boot chain is signed.

### What it costs

- **Hibernation.** A locked-down kernel refuses to hibernate in any mode,
  because a hibernation image is kernel memory written to disk and read back,
  and nothing in mainline Linux authenticates it. Laptops suspend when the lid
  closes and never hibernate ([Hibernation](hibernation.md)).
- **Out-of-tree modules.** A module that is not built inside the kernel's
  build cannot load. NVIDIA's is the only one the image carries. Anything
  else, such as a DKMS-style driver or a module in a system extension, is
  refused.
- **Low-level tools.** `/dev/mem` readers, MSR writers, `ioperm` users and
  flashing tools that poke hardware directly fail with `EPERM`.

## IOMMU

The IOMMU translates every device's DMA, so a device can reach only the memory
its driver mapped for it. Without one, any device that can master the bus, a
Thunderbolt dock or a malicious PCIe card among them, can read and write all of
memory.

- `intel_iommu=on`, on x86. AMD's IOMMU is on whenever the firmware describes
  one. Intel's is off unless asked for, because nixpkgs leaves
  `INTEL_IOMMU_DEFAULT_ON` unset.
- `iommu.passthrough=0` translates DMA for every device instead of letting a
  driver ask for an identity mapping. That is already the build's default,
  and setting it explicitly keeps a later default from changing it.
- `iommu.strict=1` invalidates the IOMMU's cache as soon as a driver unmaps a
  buffer, not in a later batch. In lazy mode a device can still reach a buffer
  for a short while after the kernel freed and reused it. The cost is
  throughput on links much faster than a desktop's.
- `efi=disable_early_pci_dma` covers the time before the kernel has set the
  IOMMU up. The firmware drops its own IOMMU setup when it hands over to the
  kernel, and a hostile device could use that gap. With this argument the
  kernel's EFI stub clears the bus master bit on every PCI bridge just before
  the handover, so nothing behind a bridge can use DMA. The kernel sets the
  bit again on the bridges above a device when that device's driver enables
  it. Devices on PCI bus 0 are not behind a bridge and are not stopped. On a
  BIOS there is no EFI stub, and the argument does nothing.

> [!NOTE]
> A virtual machine has an IOMMU only if its hypervisor emulates one (QEMU's
> `-device intel-iommu`), so the report's IOMMU row fails in most VMs whatever the
> image sets.

### If a PC stops starting

The kernel's help for `efi=disable_early_pci_dma` warns that it fails on some
hardware. Such a PC stops right after the boot menu, before the disk password.
The kernel hangs before anything can spend a [boot
try](boot-loaders.md#boot-counting), so the menu does not move on to the older
version by itself. Choose the older version in the menu. That helps only while
that version is from before this argument.

The command line is inside the UKI, so no entry in the menu starts the same
version without the argument. A build of your own can leave it out:

```nix
losos.common.hardening.iommu.disableEarlyPciDma = lib.mkForce false;
```

The installer does not use the argument, so it starting on a PC does not show
that the installed system will.

## BPF

BPF loads programs into the kernel and compiles them to machine code. Many
Linux privilege escalation bugs have gone through it.

- `kernel.unprivileged_bpf_disabled = 1`. nixpkgs' kernel already starts with
  unprivileged BPF off, through `BPF_UNPRIV_DEFAULT_OFF`, which is the value
  2, and root may turn that back on. The value 1 cannot be undone until the
  next boot. Every BPF user in the image, such as systemd's cgroup filters,
  runs as root.
- `net.core.bpf_jit_harden = 2` blinds the constants in every JIT-compiled
  program, root's included, so a program cannot plant chosen machine code in
  executable kernel memory. That attack is called JIT spraying. The value 1
  would spare root's programs, which are the ones systemd loads, but those
  are cheap to compile, so sparing them gains nothing.

## Not done

- **Secure Boot off.** Lockdown protects the kernel that is running, not the
  next one. With Secure Boot off, or on an image built without LosOS's key,
  root can still write a kernel of its choosing to the ESP and reboot into
  it. The same machines have Limine's menu editor, and a kernel started
  from an edited entry without its command line runs without the lockdown
  and the signature enforcement, which are asked for on the command line:
  press `E`, and an entry can be made to start the kernel beside a UKI with
  a command line of anyone's choosing. A BIOS machine has no Secure Boot to
  turn on, so there the editor is always this open. With [Secure
  Boot](secure-boot.md) on and LosOS's key enrolled, the firmware and shim
  refuse a boot loader or UKI that no trusted key signed, and
  [Limine](secure-boot.md#while-secure-boot-is-on) has no editor and starts
  nothing but EFI programs, which they check.
- **A menu entry without `efi=disable_early_pci_dma`.** A PC that does not
  start with the argument finds no entry for the same version without it, as
  [above](#if-a-pc-stops-starting) says.
