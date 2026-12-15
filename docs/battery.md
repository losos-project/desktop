# Battery

While a laptop runs on battery, the OS saves power on its own, and it goes
back to full speed when a charger is plugged in. It does four things:

- Runs `powertop --auto-tune`, which lets devices sleep when idle: runtime
  power management for PCI and USB devices, SATA link power management, the
  sound codec's idle timeout and a few kernel timers.
- Sets PCIe ASPM's policy to `powersupersave`, the deepest power state the
  kernel offers for PCIe links.
- Undervolts the CPU where the hardware allows it.
- Undervolts an AMD GPU that takes a voltage offset.

A desktop, a VM and any machine with no battery never run any of it.

`nixos/modules/power.nix` sets it up and `losos-power` (`src/losos-power`)
does the work.

## How it switches

One unit, `losos-power.service`, holds the battery state. Starting it is
"on battery" and stopping it is "on AC". It starts at boot when the machine is
on battery (`ConditionACPower=false`), and a udev rule starts it when the last
charger goes offline and stops it when one comes online, so USB-C chargers
count. `systemctl status losos-power` says which side the machine is on, and
`losos-power status` prints `battery` or `ac`.

`powertop --auto-tune` has no undo. Before it runs, `losos-power battery`
writes down every setting it is about to change in
`/run/losos-power/state`, and `losos-power ac` writes each one back and
undoes the voltages first. A second plug event while the first still holds
changes nothing, so the second pass cannot mistake the first one's settings
for the machine's own. Two things are not put back: the Wi-Fi adapter's and
network cards' own power settings, which `powertop --auto-tune` changes
through netlink and ethtool and which NetworkManager manages anyway.

USB keyboards, mice and touchpads are kept out of autosuspend afterwards. A
suspended input device drops or delays its first keystroke, and that costs
more than the milliwatt it saves.

## Undervolting

| Hardware | How | Default |
|---|---|---|
| Intel CPU | the voltage MSR (0x150), per plane, read back to check it took | -30 mV on core, cache, GPU, uncore and analog I/O |
| AMD Ryzen CPU | Curve Optimizer through `ryzenadj` and the `ryzen_smu` module | -10 counts, every core |
| AMD GPU, RDNA 3 and newer | `pp_od_clk_voltage`, with overdrive switched on | -30 mV |

Offsets are small on purpose. An undervolt that is too deep crashes the
machine, and every chip tolerates a different amount. These apply on battery
only and are removed on AC, so a crash cannot follow a machine onto the
charger, and a reboot clears them either way. Nothing is applied in a virtual
machine.

A CPU that ignores or refuses the offset is logged to the journal and left
alone. Intel CPUs since about 2019 often have the voltage interface locked by
firmware or microcode, some laptops have a BIOS option for it, and
`losos-power` reads the value back and says so when the CPU kept the old one.
Mobile Zen 3 and newer accept a Curve Optimizer offset, older Ryzens refuse
it. AMD GPUs older than RDNA 3 have no voltage offset to write. None of this
has been run on real hardware yet.

### Lockdown is off

Writing the voltage MSR is a raw MSR write, which kernel lockdown refuses.
That is why the PC image boots with lockdown off by default
(`losos.kernel.lockdown`, [kernel hardening](kernel-hardening.md)). Module
signatures are still enforced. On a machine with UEFI Secure Boot on, the
firmware may ask for lockdown by itself, and then the Intel undervolt is
refused and logged.

## Turning parts off

Every part has an option in the configuration, under `losos.power`:

```nix
{
  losos.power.enable = false;                      # all of it
  losos.power.powertop = false;                    # no powertop --auto-tune
  losos.power.aspm = false;                        # leave ASPM as the firmware set it
  losos.power.undervolt.intel.core = null;         # one Intel plane
  losos.power.undervolt.amd.curveOffset = null;    # Ryzen's Curve Optimizer
  losos.power.undervolt.amdgpu.offsetMv = null;    # AMD GPU
  losos.kernel.lockdown = "integrity";             # lockdown back on, no Intel undervolt
}
```

There is no page for this in Settings yet.
