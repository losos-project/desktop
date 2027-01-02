# Schizo mode

Schizo mode sends every connection the PC and its machines make through Tor.
It works like Whonix: a small gateway machine runs Tor, everything else can
reach the internet only through it, and if the gateway is down nothing goes out.

![The Network page of Settings. Schizo mode is at the top, with a switch that is off and the words "Connections go straight to the network"](images/schizo-mode-settings.png)

It is off until you turn it on, at the top of the **Network** page in Settings
or from a terminal:

```sh
losos-schizo on       # or off; the person at the screen is not asked
losos-schizo          # prints on or off
losos-schizo status   # how far it is, as key=value lines
losos-schizo check    # where a connection leaves
```

While it is on, [an icon in the top bar](derisk-session.md#indicators) says
whether Tor connects, is connected, or cannot connect and why.

The setting is the file `/var/lib/losos/schizo`, so it survives restarts and
updates. The host side is `nixos/modules/schizo.nix`, with the kill switch,
the route, the command and its unit, the progress and the kernel's settings in
`schizo-kill-switch.nix`, `schizo-network.nix`, `schizo-command.nix`,
`schizo-switch.nix`, `schizo-progress.nix` and `schizo-kernel.nix` beside it.
The gateway is `nixos/guest/tor-gateway.nix`.

> [!WARNING]
> Schizo mode hides where your connections come from. It doesn't make a browser
> or app anonymous: a site you sign in to still knows who you are, and an
> ordinary browser can still be fingerprinted. Use Tor Browser in a machine for
> browsing you need to keep apart from yourself.

## What changes when it is on

- A kill switch loads before the network. An nftables table drops everything
  the host sends except to the gateway, its own machines and the network's
  DHCP server. It loads before NetworkManager brings up any link, so nothing
  leaks during boot. Programs that bind to a network card, and routes added by
  hand, still reach nothing.
- The host's connections, and those of every machine on the machines' network,
  are routed to the gateway's inside address, `10.152.152.10`.
- Every DNS query goes to the gateway, where Tor resolves it. With the
  [ad blocker](adblock.md) on, its forwarder still answers blocked names itself
  and sends the rest to the gateway, never to its encrypted DNS resolvers,
  whatever that setting says.
- NetworkManager gives every card a random MAC address and sends no host name
  to DHCP. It reconnects each link when the mode changes, so the new address
  applies at once.
- The gateway starts. Its uplink is the only traffic the host still forwards to
  the internet.

UDP other than DNS, and all IPv6, can't go through Tor, so they are dropped.
The local network is out of reach too: printers, shares, other computers and
LosOS boxes found over mDNS. The clock isn't set over NTP while the mode is on.

## The kernel

Schizo mode also starts the PC's kernel with stricter settings. A kernel takes
them only as it starts, so they apply from the next start after you turn the
mode on, and until the next start after you turn it off. Schizo mode restarts
the PC every four hours, so they apply after four hours at the latest.
`losos-schizo status` prints `kernel=active` once they do, and `kernel=restart`
while a restart is still needed.

| Setting | What it does | What you may notice |
| --- | --- | --- |
| `efi=disable_early_pci_dma` | Until the kernel has set the IOMMU up, no device behind a PCI bridge can read or write memory. | Some PCs do not start, see below. |
| `lockdown=confidentiality` | Not even root can read the kernel's memory or change the running kernel. | CPU undervolting on an Intel CPU is refused ([Battery](battery.md)), and so are kernel tracing and profiling. |
| `mitigations=auto,nosmt` | Turns hyper-threading off on a CPU with a flaw that needs it off. | Programs that use many threads are slower on such a CPU. |
| `slab_nomerge`, `page_alloc.shuffle=1`, `init_on_alloc=1`, `randomize_kstack_offset=on` | Make a bug in the kernel's memory handling harder to use. | |
| `proc_mem.force_override=ptrace` | Only a debugger can write to another program's protected memory. | |
| `vsyscall=none` | Removes code that sits at the same address in every program. | Programs built for very old systems may crash. |
| `debugfs=off` | Removes the kernel's debugging files. | |
| `random.trust_cpu=off`, `random.trust_bootloader=off` | The kernel collects its own randomness before it relies on any. | |

Most of them are [Kicksecure](#service-machines)'s, from the same list the
gateway uses. 32-bit programs still run, because Steam needs them.

Each UKI carries two command lines under one signature, the normal one and
this one (`nixos/modules/uki.nix`), so this works with [Secure
Boot](secure-boot.md) on. `losos-limine-menu` writes the boot menu for the one
the mode asks for. A version from before these settings starts as it always
did.

### If the PC does not start

The kernel's help warns that `efi=disable_early_pci_dma` fails on some
hardware. Such a PC stops right after the boot menu, before it asks for the
disk password. Turn it off and on, and choose the entry that ends in "(standard
kernel settings)". Schizo mode's network side is still on in that start. The
menu does not remember the choice, so you have to make it at every start,
or turn the mode off.

### What the disk shows

The boot menu has to be readable before the disk is unlocked. So somebody who
has the disk, and not its password, can see in `limine.conf` that schizo mode
is on.

## The steps Settings shows

While the mode is on, the Network page lists what is done and what is left.
Each step comes from a line of `losos-schizo status`:

| Step | Done when |
| --- | --- |
| Block every other way out | `kill-switch=on` |
| Send every connection to the gateway | `route=on` |
| Start the Tor gateway | `booted=yes`, which means that its Tor has answered |
| Reach the Tor network | `tor-progress` is 15 or more |
| Fetch the list of relays | `tor-progress` is 75 or more |
| Build a circuit | `tor-progress` is 100 |
| Look names up through Tor | `tor=connected`, after a name was resolved through Tor |
| Check where connections leave | `losos-schizo check` printed `leaves=tor` or `leaves=edge` |

`tor-progress` is Tor's own percentage and `tor-step` its name for what it
does. When something holds Tor up, `tor-problem` is Tor's word for it, such as
`NOROUTE` or `CLOCK_SKEW`, and Settings says what that means. `emulated=yes`
means that the PC has no hardware virtualization. The gateway then takes several
minutes to start.

In the gateway, `losos-tor-status` (`src/losos-tor-status`) asks Tor on its
control socket. It passes on the percentage, the step and the problem, and
never which relays Tor uses. Only the host's root can call it, over vsock with
[losos-vm-call](network-machine.md). On the host that is
`losos-schizo-progress.service`, which runs while the mode is on and writes
the answers to `/run/losos-schizo-progress/status`. Its status text, which
`systemctl status` shows, starts with one of these:

- `Connecting to Tor`, with the percentage
- `Connected to Tor.`
- `Not connected: `, with the reason. Tor keeps trying.

`losos-schizo check` asks `https://check.torproject.org/api/ip`, which says
whether it was asked from a Tor exit. Settings asks once after Tor has
connected, and again every 30 seconds until the answer settles it. `leaves=edge`
means that an [edge](#through-an-edge) is set and answered,
`leaves=nowhere` that no answer came, and `leaves=unknown` that the Tor
Project doesn't know the exit, which happens with new ones.

## The gateway

The gateway is a NixOS machine whose only job is Tor. It copies Whonix's
Gateway design, including its internal address.

| Card | Network | Address | What it does |
| --- | --- | --- | --- |
| uplink | `losos-torext` | `10.152.192.2/24`, router `.1` | Reaches the internet through the host's NAT. Only Tor's own user may send anything out of it. |
| inside | `losos-tor` | `10.152.152.10/18` | Receives everything the host routes to it. The host is `.11`, where Whonix puts its first Workstation. |

On the inside card, Tor takes everything:

| Traffic | Where it goes |
| --- | --- |
| TCP to any address | Tor's TransPort, 9040, which opens the same connection through Tor |
| DNS, UDP port 53 | Tor's DNSPort, 5300 |
| SOCKS on `10.152.152.10:9050` | Tor's SocksPort, for programs that ask for Tor themselves |
| Anything else | Dropped |

Every port isolates streams as Whonix's do: different clients, destinations and
SOCKS usernames get separate circuits. A `.onion` name looked up through the
DNSPort gets an address the TransPort maps back to that onion, so onion
services work for any program, not only a browser. The gateway forwards
nothing, has no login account and no resolver of its own.

Its state is a 256 MiB disk under
`/var/lib/losos-service-machines/losos-tor-gateway`. It keeps Tor's guards,
which Tor picks once and keeps for months, so you aren't handed a new, possibly
hostile, entry relay on every boot.

## Through an edge

When the PC has a LosOS edge, schizo mode sends connections out from that edge
instead of a Tor exit, so sites see the edge's address. The edge is chosen as
everywhere else in LosOS and reached at its onion address, so your network
still sees only Tor and the edge never sees your address.

```
apps → gateway → Tor → the edge's onion service → edge → the internet
```

The edge's onion address and credentials come with the PC's enrolment, so the
PC never asks the edge for them in the clear. While an edge is set, the host
keeps them in `/run/losos-schizo/edge/edge.json`, readable only by root and by
QEMU's own user, which reads it for the gateway. The
gateway sees that directory read-only at `/run/losos-edge` and checks every two
seconds whether the file exists:

- If it does, every TCP connection from the inside goes to `losos-edge-chain`
  on `10.152.152.10:9041` instead of the TransPort. The chain dials Tor's SOCKS
  port, reaches the edge's onion, and asks the edge to open the connection the
  program wanted.
- If it doesn't, TCP goes to the TransPort as before.

The chain reads the file for every connection. Connections to onions always
stay on the TransPort. The chain gives Tor a SOCKS username per client and
destination port, so programs and services don't share circuits.

It fails closed like the rest of the mode. Once an edge has been set, or found
on the local network while the mode was on, the file stays even when the edge
is unreachable, so connections fail instead of leaving through a Tor exit. Only
a PC that never had an edge goes straight out through Tor.
`losos-schizo status` prints `edge=set` or `edge=none`. Names are still
resolved by Tor's exits through the DNSPort, not by the edge.

## Service machines

The gateway is a service machine (`nixos/modules/service-machines.nix`): a
machine the OS runs part of itself in, not one you create. It has no disk
image. The host boots it from its own store, the kernel and initrd by path and
the store shared read-only over 9p, as NixOS's test VMs boot. It uses the
image's kernel, so it costs `/usr` only what it doesn't share with the host, is
covered by the verity hash, and gets updated the next time it starts. Its root
is a tmpfs, and anything it keeps lives on its state disk.

Each one is a unit, `losos-service-machine-<name>.service`, that
[runs QEMU itself](hypervisor.md#lososs-own-machines), on KVM when available and
emulated otherwise. Its `pm:` metadata marks it as a service, so the Machines
app, palette, overview and top bar hide it.
`journalctl -u losos-service-machine-losos-tor-gateway` has what the gateway said
on its console.

Every NixOS service machine gets Kicksecure's hardening
(`nixos/guest/kicksecure.nix`). Kicksecure is the Debian derivative Whonix is
built on. The machine takes the settings from its security-misc package, not
its Debian, so it stays part of the verified image:

- Kicksecure's kernel command line: no merged slab caches, memory zeroed on
  allocation and free, a random kernel stack offset, no vsyscalls or 32-bit
  system calls, and every CPU mitigation with SMT off.
- Its sysctls. Kernel pointers and logs are hidden. Unprivileged BPF, io_uring,
  kexec, SysRq and ptrace are off. There are no core dumps. Pings, redirects,
  source routes and router adverts get no answer.
- Its disabled kernel modules: rare network protocols and file systems, network
  file systems, FireWire, Thunderbolt and GPS. A machine that needs one lists it
  in `losos.service.kicksecure.allowModules`.
- No SUID programs except `unix_chkpwd`, which PAM needs to start a session, no
  sudo, and a locked root. A machine that needs another SUID program lists it in
  `losos.service.kicksecure.wrappers`.

So the gateway is what Whonix's Gateway is: Kicksecure with Tor. The settings
are data in `nixos/guest/kicksecure-settings.nix`, so a BusyBox service machine
can boot with the same command line and sysctls.

Most service machines are lazy. The gateway starts when schizo mode turns on and
stops when it turns off, so a PC that never uses the mode never runs it. Its
state disk is created on first start. Its balloon reports freed pages and the
host takes them back, so an idle gateway holds little more memory than Tor
uses.

## How it fails

The kill switch guarantees that schizo mode fails closed. The routing only
makes things work:

- If the gateway is stopped, crashed or starting, the route leads nowhere and
  every other way out is dropped.
- If Tor hasn't built a circuit yet, the gateway accepts connections and closes
  them. Settings shows [the step it is at](#the-steps-settings-shows).
- If the gateway's bridges are gone, so is the route, and the kill switch still
  drops everything else.

If the gateway has stopped, Settings has a button that starts it again. Turning
the mode off removes the kill switch,
routes and DNS change, stops the gateway, and reconnects each link with its
real MAC address.

## The network machine

When the [network machine](network-machine.md) holds the network cards, it
routes for the host and every machine. It is then also the gateway's router on
`losos-torext` and the host's way to it on `losos-tor`, and it handles routing,
DNS and MAC addresses itself while schizo mode is on. The host's two bridges
then carry no host address, and its kill switch lets out only traffic to the
network machine.

A card that the host [had to keep](network-machine.md#without-an-iommu) is the
exception, and most virtual machines have one. The network machine reaches the
internet through it, so Tor's own connections come back to the host over
`losos-wan0` and leave by that card. The kill switch lets out what comes from the
network machine's address on that bridge, which in schizo mode is the gateway's
and nothing else, and the DHCP that gives the card its address. The host gives
that card a random MAC address itself.

`schizo-host.nix` reads `losos.machines.network.enable` to tell
which case applies.

So the network machine has to know the mode, or it would let the host's
connections out directly. `losos-schizo-hold` on the host
(`nixos/modules/schizo-hold.nix`) tells it, before it starts and as soon as the
mode is turned on, with a file in its share. Nothing but `losos-schizo off`
takes the file away. If a service the gateway needs stops, starts again or
fails, the network machine stays in schizo mode and nothing
goes out until the gateway's link is back. `losos-schizo on` starts again
whatever has stopped.

## Testing

`nix build .#checks.x86_64-linux.schizo` runs `nixos/tests/schizo.nix`. The
test's internet runs its own Tor network: a directory authority and two relays
on Tor's testing settings, as chutney builds one. The gateway is the image's,
pointed at that authority with an `%include`. The test checks that:

- With the mode off, the web server sees the host.
- With it on, the kill switch drops traffic sent straight out of the card, and
  the card has a random MAC address.
- The web server sees a Tor exit for the host's connections, its DNS lookups,
  and a machine on the machines' network.
- `losos-schizo status` has every step done, and `losos-schizo check` finds
  that connections leave through Tor.
- With the gateway stopped, nothing gets out.
- The mode survives a restart, with the kill switch up before NetworkManager.
- Turned off, everything is back as it was.

`secure-boot` starts the signed UKI with schizo mode's kernel settings and
checks that the kernel has each of them. `limine-menu` checks the menu with the
mode on and off.

`schizo` runs without the network machine. `schizo-network-machine` runs the
same checks with it, on a host that keeps its card, which is how LosOS runs in a
virtual machine. Both boot real machines and are slow without KVM.
`schizo-kept-card` needs neither: a network namespace stands in for the network
machine, and the test checks that it gets out by the host's card while the mode
is on, that nothing else does, and that the card has a random MAC address.

`schizo-hold` checks that the network machine is told the mode before it starts
and for as long as the mode is on, whatever else on the host stops.
`tunnel-guard` runs the network machine's own program and checks that nothing
goes out by a card while the gateway's link is missing.
