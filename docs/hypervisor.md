# Virtual machine desktop

On a PC, LosOS Desktop is a hypervisor with a desktop on top, like
[Qubes OS](https://www.qubes-os.org). Linux with KVM runs the machines
directly on the processor's virtualisation extensions, which makes it a type-1
hypervisor the way Xen is under Qubes. The host keeps only what drives the
hardware and the desktop: the kernel, systemd, libvirt, derisk and the host's
settings. Your apps are meant to run in machines. Each machine has a colour
label, and its windows carry that colour.

[libvirt](https://libvirt.org) runs the machines you make. `losos-machine`,
virsh and virt-manager all talk to `qemu:///system` and see the same machines.
The machines the OS runs parts of itself in are not libvirt's:
[systemd starts their QEMU](#lososs-own-machines). Yours will follow
([Who keeps the machines](#who-keeps-the-machines)).

## The host

`nixos/modules/libvirt.nix` turns the PC into the host:

- libvirtd runs from boot, with QEMU for the PC's architecture and KVM where
  the processor has it. Without hardware virtualisation the image is the same,
  and machines run slowly under emulation.
- `LIBVIRT_DEFAULT_URI` is `qemu:///system` in every session, so `virsh`, `losos-machine`
  and virt-manager find the machines without being told. A per-user
  `qemu:///session` would see none of them, and could not give a machine a
  vsock device, because `/dev/vhost-vsock` belongs to root.
- The `default` storage pool (`/var/lib/libvirt/images`) and network start with
  the host. The oneshot `libvirt-defaults` defines the pool through libvirt's
  API at boot, so changes you make to it in virt-manager stick. The network is
  [LosOS's own](#the-machines-network).
- Machines that still run when the PC shuts down are asked to shut down too, and
  get two minutes for it. They start again with the PC. Their memory is never
  written to disk, which is libvirt's default on NixOS: it holds sign-ins and
  the keys of open disks, and root is only encrypted with a
  [PIN](installer.md#asking-for-a-pin-at-startup).
- QEMU runs as `qemu-libvirtd`, with no capabilities. NixOS's default is root,
  and then a guest that breaks out of QEMU is root on the host. libvirtd stays
  root and opens the vsock, network and TPM devices for QEMU, and gives that
  account the disks and passed-through devices of a machine while it runs. The
  folders a machine sees over 9p are read by QEMU itself, so they must be
  readable by it. A machine you define by hand can't use a disk or CD inside your
  home, because a home is closed to every other account. Put it in the pool, as
  `losos-machine` does.
- `vhost_vsock` loads at boot. It is the host's end of each machine's
  virtio-vsock device, which carries the machines' windows.
- waypipe is installed. The desktop runs `waypipe client` for each running
  machine to turn the guest's output back into Wayland.
- swtpm and virt-viewer are installed for
  [machines that install from a CD](#machines-from-an-installer-cd). swtpm is
  the TPM for a Windows machine, and virt-viewer shows a machine's own screen.
- polkit lets the `wheel` group, where first-boot setup puts the first account,
  use `org.libvirt.unix.manage` without a prompt. Giving a machine a host disk
  is an administrator's power anyway. Everyone else gets asked for an
  administrator's password. Every account gets a read-only connection, so every
  session can frame machine windows: it shows which machines exist and run,
  their labels, and which vsock address belongs to which machine.

All of this is state under `/var/lib/libvirt` and `/run/libvirt` on the root
partition. The verity `/usr` and the [update model](systemd.md) stay the same.

## LosOS's own machines

A service machine, one of `losos.serviceMachines`, is run by its systemd unit,
`losos-service-machine-<name>` (`nixos/modules/service-machine-unit.nix`):
sys-net, sys-files, sys-shares, sys-portal, sys-vpn, sys-usb, sys-bluetooth, the
Tor gateway and the eID machine. A [disposable machine](peripherals.md) is an
instance of a template unit, `losos-disposable-<kind>@<vsock address>`.

- QEMU runs as a user that only this machine has, `losos-vm-<name>`, with no
  capabilities and no sight of a home. It can write only to its own `/tmp`, its
  state disk in `/var/lib/losos-service-machines/<name>`, and a folder it is
  told it may write, which only sys-bluetooth has.
- Of the devices, it can open `/dev/kvm`. systemd opens `/dev/vhost-vsock` for
  it, so the unit is the only way to a vsock address. The kernel gives an
  address to one machine at a time.
- A network card is a tap device, `vnet-<number>`, that root makes, puts on its
  bridge and gives to the machine's user (`service-machine-card.nix`). QEMU
  itself can make no network connection. A machine without a card has no
  network at all.
- PCI devices leave the host through `losos-passthrough`. The machine's user is
  given the file of their IOMMU group, and nothing else of `/dev/vfio`.
- Before QEMU starts, root puts the machine's definition in
  `/run/losos-machines`, and removes it once QEMU has ended, also when it was
  killed. The definition is written the way libvirt writes one.
- QEMU's monitor is a socket in `/run/losos-vm/<name>`, which only root and that
  QEMU reach. `losos-vm` (`src/losos-vm`) uses it to ask the machine to shut
  down, and to plug in network cards and USB devices. It opens a USB device and
  hands it to QEMU open, so QEMU needs no right to it.
- A folder the machine may write as a person comes from virtiofsd, over a socket
  that only `losos-vm-<name>` may open. For sys-portal, virtiofsd runs as the
  person.
- What a machine says on its console is in its unit's journal.

Stopping the unit asks the machine to shut down and ends QEMU after half a
minute. A machine the host can't do without, sys-net, is started again whenever
its QEMU ends.

The host's services ask one Rust crate, `losos-machines` from
`losos-project/common`, which machine is calling. It looks in
`/run/losos-machines` and in libvirt. When both name a machine for one address,
or libvirt can't be asked, it names none, and the caller is refused.

`nixos/tests/unit-machine.nix` and `nixos/tests/qemu-user.nix` test how QEMU is
confined, and that each machine can read the folders it is given.

## Who keeps the machines

`losos-machine-keeper` (`src/losos-machine-keeper`) keeps the machines you make
and runs QEMU for each, without libvirt. So far it runs the
[Agent's machine](agent.md): `losos-machine`, Machines and virt-manager still
make libvirt's.

- A machine's definition is `/var/lib/losos-machine-definitions/<name>/machine.xml`,
  in the XML that libvirt writes. The keeper reads what LosOS uses of it and
  refuses the rest by name, so a machine never starts without something it had.
  Every account may read it, and the definition of a machine that runs is in
  `/run/losos-machines` too, with its vsock address and network ports.
- What changes a machine is asked over the system bus, at `org.losos.Machines`.
  Programs of an administrator make, start, stop and remove machines without a
  prompt (`org.losos.machines.manage`). Everyone else is asked for an
  administrator's password.
- Giving a machine a disk, a file, a folder, a network or a device of the PC
  takes the password every time (`org.losos.machines.give-host`), and the prompt
  names what it gets. Whoever may do that can read and change everything on the
  PC. A machine keeps what it was given when it is defined again.
- Only root can say that a machine is a part of LosOS, give it a fixed vsock
  address or an encrypted disk, or make one for another person.
- Each machine is a unit, `losos-machine@<name>`. Its QEMU runs as an account
  that is there only while it runs, with no capabilities and no sight of a home.
  Root opens its disks, keys and devices and hands them over open, so QEMU has
  the right to open none of them. A file you gave a machine can't be swapped for
  a link to another.
- Disks stay in `/var/lib/libvirt/images`, and firmware variables and TPMs where
  libvirt had them, so an earlier version of LosOS still finds them. What a disk
  is a layer over is written in the definition. It is never read from the disk
  itself, where the machine could write the name of any file of the PC.
- A machine's screen is a SPICE socket in `/run/losos-machine-screens`, which
  the keeper opens to whoever may manage machines and asks for it.
- When the PC shuts down, machines are asked to shut down too and get two
  minutes. They start again with the PC.

`losos-machine-keeper carry` takes over the machines that libvirt kept.

`nixos/tests/machine-keeper.nix` tests who may do what, how QEMU is confined,
and that a machine of libvirt's comes along with its disk, variables and TPM.

## Machines

`losos-machine create` makes machines (`src/losos-machine`). It talks to
libvirt's own protocol through the `losos-libvirt` crate from
`losos-project/common`: the machine's definition, its volumes in the pool and
the upload of an image into it all go through libvirtd, so the daemon owns what
it makes and nothing links `libvirt.so`. In libvirt, a machine has three parts:

- A template: a read-only volume in the `default` pool, shared by every
  machine made from it.
- A disk: a qcow2 overlay on the template in the same pool, holding only the
  machine's changes.
- A definition: a persistent domain with UEFI, a virtio disk, a network card on
  `default`, a QEMU guest agent channel, and a vsock device whose address
  libvirt picks. It has no graphics card and no USB controller. Its
  `<metadata>` holds the label and template.

By hand, `losos-machine` does what the Machines app does:

```sh
losos-machine create work \
  --image /run/current-system/sw/share/losos/machines/losos-guest.qcow2 \
  --label blue --memory 4096 --cpus 4 --disk 64
losos-machine start work
losos-machine list
losos-machine stop work        # asks the guest to shut down
losos-machine kill work        # pulls the plug
losos-machine remove work      # the machine and its disk; the template stays
```

The template becomes a read-only volume named after it and its digest
(`pm-template-<name>-<digest>.<format>`), so every machine made from one image
shares it. A machine's disk, `pm-machine-<name>.qcow2`, is a qcow2 overlay on
it, as large as `--disk` says and never smaller than the template. The volume
and metadata names are the ones machines made by earlier releases have, so
those machines keep working. A qcow2 image that reads part of its disk from
another file is refused, because libvirt would open the file it names, any disk
of the host included, as root. `qemu-img convert` makes a complete copy of an
image you trust. Making a machine takes back what it made if a later step
fails, and removing one deletes only its own disk, never a template or CD
another machine may share.

derisk's Machines app lists them, creates new ones from the templates under
`share/losos/machines` with `losos-machine create`, and starts, shuts down and
removes them. For a running machine it lists the machine's apps and opens them.

Most people never need it. The machines are out of sight until you turn on
**Show virtual machines** in Settings, under System (`machines.show` in
`settings.conf`). With it off there is no Machines app, no overview card, no
top-bar dot and no palette row to start or stop a machine, and the desktop
looks after the machines itself ([Out of sight](#out-of-sight)). The sections
below describe what you get with it on.

## Out of sight

With **Show virtual machines** off, which is the default:

- The palette offers the apps of the OS's own machines, such as Danube's,
  under their plain names. It offers nothing about starting,
  shutting down or showing a machine, and no other machine's apps.
- Windows from a machine still carry the machine's label colour and name, so
  you can tell where a window came from. That is a security marker and does not
  manage anything.
- A machine the desktop starts for an app is shut down again two minutes after
  its last window closes, or ten minutes after the app was opened if it never
  drew one. Machines started any other way, such as with `losos-machine start` or
  virt-manager, are left alone.
- While a machine starts, the bar names the app you opened, as in "Maps is
  starting", and the Store says it is starting while its machine does. If the
  machine can't start, a notification names the app and says why.

## Starting, running or failed

libvirt calls a machine running as soon as it is switched on, long before
anything in it answers. derisk calls it **starting** until its guest agent
connects, which it reads in the machine's libvirt XML (the agent's channel has
`state='connected'`), and **running** from then on. A machine without that
channel counts as running at once. A machine that didn't start says **failed**,
with libvirt's reason. The Machines app says so for each machine, those LosOS
runs for itself included, and the bar's dot is a ring until the machine runs.

## The machines' network

LosOS makes the networks machines are on itself (`nixos/modules/machine-networks.nix`).
Each is a bridge from a unit of its own, `losos-bridge-<name>`. libvirt starts
no network, address server or firewall rules for them. It only plugs a machine's
card into a bridge that is already there.

Most machines are on `virbr0`, which libvirt calls `default`:

- The host is `10.139.122.1/24` on it. The range is not libvirt's own
  `192.168.122.0/24`, because LosOS in virt-manager or GNOME Boxes gets its
  network from a router at `192.168.122.1`, and two networks can't share it.
- `losos-machine-dns` (`nixos/modules/machine-dns.nix`) is dnsmasq as a user of
  its own. It gives the machines addresses and answers their names. Its leases
  are in `/var/lib/losos-machine-network/leases`.
- The nftables table `losos-machines` puts the machines behind the host's
  address. Nothing outside can open a connection to one. The firewall accepts
  only DHCP and DNS from them.
- The network has no IPv6.

libvirt's own definition of `default` stays on the disk, unused, for an earlier
version of LosOS that the computer may go back to. Changes made to that network
in virt-manager have no effect.

Schizo mode and the VPN have two bridges each. The host has no address on them
while the network machine routes them, and forwards nothing to or from them.

## Names on the network

The host's NAT carries no multicast between `virbr0` and the host's networks,
so a machine's own mDNS query would never reach a LosOS box, printer or PC on
your LAN. The host is on both networks, so it looks `.local` names up for the
machine:

1. The guest's resolved does no mDNS or LLMNR. NetworkManager gives the link
   on `default` the routing domain `~local` through `ipv4.dns-search`, so
   `.local` lookups go to the DNS server from DHCP, the host at
   `10.139.122.1`. Without that routing domain, resolved never sends `.local`
   names to a unicast server.
2. `losos-machine-dns` on `virbr0` answers from the host's resolver,
   `/etc/resolv.conf`, which is resolved's stub.
3. The host's resolved asks every link it does mDNS on, the LAN and `virbr0`
   alike, and returns the address.

The machine reaches that address through the NAT like any other. While a LosOS
boxes machine runs, a box's name is the exception: dnsmasq answers with that
machine's address, and the connection goes through it
([From the other machines](losos-boxes.md#from-the-other-machines)). Because
nothing in the machine multicasts, it never answers or announces on `virbr0`.
A machine installed from a CD does whatever its own system does, usually Avahi
on `virbr0` alone.

`nixos/tests/machines.nix` checks this: a machine made from the template looks
up `lanbox.local`, a test machine on the host's LAN that answers only over
mDNS, and pings the address it gets.

## Labels on the network

Every machine `losos-machine` creates is on `virbr0`, where the NAT alone would let it
reach the host, the LAN and every other machine. The machine's label decides
what it reaches instead:

| Machine | Reaches | Does not reach |
| --- | --- | --- |
| Red | the host's DHCP and DNS, the internet | the host's other services, the LAN, LosOS boxes, any other machine |
| Any other label | the host, the LAN, the internet, machines with its own label, the LosOS boxes machine | machines with other labels, red machines |
| No label (made outside `losos-machine`) | the same, with the other machines without a label | labelled machines |
| The LosOS boxes machine | every machine but a red one | red machines |

Red is for untrusted work, and red windows also cannot be kept on top. A red
machine still reaches the internet, but whatever runs in it cannot probe the
router, a printer, a LosOS box or the other machines.

`losos-machine-labels` (`nixos/modules/machine-labels.nix`) enforces this with
a bridge-family nftables table, `losos-machine-labels`, that filters between
`virbr0`'s ports. Rules in the host's own tables could not, because machines on
one bridge reach each other without the host routing anything. libvirt runs the
program as a hook whenever a machine starts or stops, with the machine's
definition on stdin. It reads the label from `<metadata>`, or recognises the
LosOS boxes template, and puts the machine's ports into that label's set.

Each port must send frames from its registered MAC before the bridge learns
that address. ARP is accepted only when the sender MAC and IPv4 address match
the port's current DHCP lease, and lease changes refresh those bindings.
Guest IPv6 neighbour advertisements and non-DAD solicitations are dropped until
the network has an authoritative per-port IPv6 binding. The guest's label also
follows traffic routed through the host, so sending to a peer via
`10.139.122.1` does not get around the label checks.

The table fails closed:

- A port no hook has named, such as a card hot-added to a running machine, is
  blocked until a hook registers it.
- An unknown label is treated as red.
- If the table is missing, the next machine start recreates it.
  `losos-system reload losos-machine-labels` rebuilds it from the running machines.
- A label changed while the machine runs applies from its next start, because
  libvirt runs no hook on a metadata change.

`nixos/tests/machine-labels.nix` checks every row of the table, with network
namespaces standing in for machines of each label and one real machine that
libvirt starts and stops.

## A machine's windows

A machine has no screen. Its windows reach the host's desktop over
virtio-vsock, and the desktop identifies the machine by where the connection
came in, never by anything the guest says:

1. In the guest, the app runs under `waypipe --vsock -s 2:7350 server`, which
   carries its Wayland connection to the host (vsock address 2), port 7350.
2. systemd listens on that port from boot (`losos-machine-windows.socket`), so
   no account can take it. The kernel stamps each connection with the sender's
   vsock address, and `losos-portal windows` asks libvirt which machine has that
   address now.
3. It carries on as the person the machine was made for, or as the person in
   front when the machine is nobody's, and hands the connection to the machine's
   `waypipe client` in their session. That connects to a Wayland socket the
   compositor opened for that machine alone, under
   `$XDG_RUNTIME_DIR/derisk/machines`. The windows of a machine whose person is
   not signed in are refused.
4. The compositor tags every client of that socket with the machine's name,
   through the same security-context mechanism as Flatpak's sandbox. The
   machine's windows get none of the privileged protocols, such as reading
   other windows, placing themselves over them, or synthetic input.
5. Windows have no title bars. While a machine's window has focus, derisk
   fills the top bar with the machine's colour and puts its name before the
   title. Each of the machine's windows has a border in that colour, focused or
   not, and the top bar shows a dot in that colour for each running machine.

To start an app, derisk asks libvirt to run the guest's `losos-guest-run` with
the app's desktop file ID through the QEMU guest agent. That starts the app as
the guest's user under waypipe.

## On the desktop

With **Show virtual machines** on, machines are one step away wherever the
desktop starts things:

- The command palette offers "Start work" for a stopped machine, "Terminal in
  work" for each of its apps, and "Shut down work" while it runs. A stopped
  machine's apps come from the list it last reported, or from its
  [template's app list](#the-guest-template) if it never started. Picking one
  starts the machine and opens the app once the guest agent answers, waiting
  up to two minutes. A machine that is still provisioning, such as
  [Danube's first boot](#the-danube-machine), is still starting then, and a
  notification says the guest agent did not answer; open the app again in a
  few minutes. The label colour is a search word, so "blue" finds the
  machine whose windows are blue. The rows come from a palette plugin fed by
  the session itself, and no other connection to derisk can impersonate it.
- The overview has a Machines card with the number of running machines, a
  start or shut-down button for each, and a link to the Machines app.
- With **Open apps in work** ticked in the Machines app, apps you start from
  the app grid or palette open in that machine, by the same desktop file ID,
  starting it first if needed. derisk's core apps, such as Files and Settings,
  stay on the host, and so does everything once the machine is removed. An app
  the machine lacks opens nowhere, and the session log says why.
- A machine with a screen, such as Windows or one installing from a CD, gets
  its screen in a virt-viewer window framed in its colour. Closing the window
  hides the screen until the machine restarts or you pick "Show win's screen"
  in the palette.
- **Keep on Top**, in a window's menu and the palette, works for any window
  except a red machine's. A red window that asks to be raised gets attention
  instead of focus, so untrusted work cannot cover a window to imitate it.

## The guest template

The image ships templates under `share/losos/machines` on
`XDG_DATA_DIRS`, inside the verity-protected `/usr`:

- `losos-guest.qcow2`, the LosOS guest, for your own apps.
- `losos-boxes.qcow2`, the [LosOS boxes machine](losos-boxes.md#the-losos-boxes-machine),
  the one machine that talks to LosOS boxes.

Both are the machine in `nixos/guest/common.nix` with different apps:
`nixos/guest/default.nix` adds the Calculator, and `nixos/guest/boxes.nix`
adds `losos` and box discovery. Next to each template is `<name>.apps`, written at build time with
what `losos-guest-run --list` prints in that guest, so the desktop can offer a
machine's apps before it has ever started.

`nixos/modules/machines.nix` builds each guest with the image's package set and
turns it into a template. The templates are the option `losos.machines.guests`,
one NixOS module per template name. A part of the OS that needs its own machine
adds one there, as `nixos/modules/losos-boxes.nix` does. An update brings new
templates, and existing machines keep the old ones.

A part of the OS can also have the host create its machine with
`losos.machines.system.<name> = { template; label; }`, plus `memory` and
`disk` when the defaults of `losos-machine create` are too small. `losos-system-machines` creates each
one once at boot and records it under `/var/lib/losos-machines`, so a machine
you removed in the Machines app stays removed.

### The LosOS guest

The guest boots its UKI from the ESP's fallback path, with no boot loader. Its
root is one ext4 partition holding the Nix store and state, as small as the
store allows. The disk is as large as `losos-machine create --disk` says, 32 GiB
by default, and systemd-repart in the initrd grows the root over it on first
boot. The qcow2 holds only what the build wrote: 0.96 GB for the reduced build
described below, more with all apps. The guest has:

- The QEMU guest agent, through which the host starts apps.
- One account, `user`, with no password and no login. Its systemd manager runs
  from boot through lingering, and its apps run under it.
  `nixos/modules/home-folders.nix` creates the XDG base and user directories,
  `user-dirs.dirs`, and the fonts, icons and derisk folders that Danube shows.
- A waypipe server in that manager:
  `waypipe --vsock --socket 2:7350 --no-gpu --display wayland-0 server`. Apps
  find it as `WAYLAND_DISPLAY=wayland-0`, and each connection becomes a vsock
  stream to the host on port 7350. There is no GPU, so apps draw with Mesa's
  llvmpipe and lavapipe into shared memory.
- xwayland-satellite, an X server at `DISPLAY=:0` that turns X11 windows into
  Wayland ones, for X11-only apps such as
  [the Slovak eID klient](tokens.md#the-slovak-eid).
- The host's security keys and smart card readers, lent by
  [losos-tokens](tokens.md).
- Apps: `derisk-terminal` (drawing in software), Danube, and derisk's
  Calculator, the one derisk core app that is its own window (`derisk-gpui`).
  [Flatpak apps](flatpak-apps.md) are the host's, and one that you trust less
  can have [a machine of its own](app-machines.md).
- NetworkManager with NixOS's defaults, taking an address from `default`.
  resolved answers DNS and asks the host for `.local` names
  ([Names on the network](#names-on-the-network)).

The host runs `losos-guest-run` in the guest through the agent:

- `losos-guest-run --list` prints one line per app: its desktop file ID, a tab,
  and its name. It reads the user's desktop files, then the user's and the
  system's Flatpak exports, then the system's. It skips hidden entries,
  terminal apps and non-applications.
- `losos-guest-run <desktop file ID>` runs the app's `Exec=` line, without field
  codes, in a login shell as a transient unit of the user's manager
  (`systemd-run --user --machine=user@.host`). It returns once the app starts.

A reduced guest, without Danube, Flatpak and the Calculator, was booted from
the template under libvirt with TCG, no KVM, no network and no vsock device. It
answered the agent within two minutes, with its root grown from 3.3 GiB to fill
an 8 GiB disk. `--list` showed foot's three desktop entries, and
`losos-guest-run foot` started foot, which connected to the waypipe server.
waypipe then failed to reach the host, because there was no vsock device.

### The Danube machine

The browser runs in its own machine, `danube`, labelled green, made from
Arch's cloud image (`nixos/modules/danube-machine.nix`). The host creates it
at first boot and does not start it. Opening Danube from the palette starts
it. At that first boot, cloud-init provisions it from a CD
(`nixos/modules/danube-machine-cd.nix`) the way the Linux tools CD's
`setup.sh` does by hand, and builds the browser from the CD's vendored
sources against Arch's WPE WebKit, which takes several minutes.

The QEMU guest agent stays down until that is done: `danube`,
`losos-guest-run`, `/etc/losos-guest-user`, the waypipe server and lingering
for `user` are all in place first. Arch's `qemu-guest-agent` package does
not enable the unit on install, but its udev rule would start it as soon as
the virtio serial port is there, so the CD's script masks the unit before
`pacman` and unmasks it only at the end. Until then derisk calls the
machine **starting**. Opening Danube waits up to two minutes for the guest
agent; if the first-boot build is still going, a notification says Danube
could not start because the guest agent did not answer. Open it again once
the build has finished.

## Peripherals

USB controllers, Bluetooth radios and the devices plugged into them don't
belong to the host either. sys-usb, sys-bluetooth and a disposable machine per
device drive them, and the host keeps the keyboard, pointer and security keys.
The Machines app hides these machines. [Peripherals](peripherals.md) describes
them.

## Machines from an installer CD

A machine can also start empty and install a system from a CD, like a PC:

```sh
losos-machine create win --installer Win11_24H2_English_x64.iso --system windows --label red
losos-machine create fedora --installer Fedora-Workstation-Live-43.iso --label green
```

Each CD becomes a read-only volume in the `default` pool, shared by every
machine given the same file. The disk starts empty. The machine boots its disk
first, and the first CD while the disk is empty, so the installer runs once and
the installed system starts after it. Such a machine has a SPICE screen
attached through libvirt, never on a port, and with no clipboard channel. It
also has a USB tablet, and its CDs are on SATA, which every installer supports.
The desktop shows the screen in its own window
([On the desktop](#on-the-desktop)). Outside a session, run
`virt-viewer --attach -c qemu:///system win`.

`losos-machine` also attaches the image's guest tools CD for the machine's
system, from `share/losos/machines/<system>-tools.iso`. `nixos/modules/machines-tools.nix`
builds it from `nixos/guest-tools/`.

### Windows

A Windows machine gets what Windows 11 expects of a PC: UEFI, a TPM 2.0 from
swtpm (kept and deleted with the machine), Hyper-V enlightenments when the host
has KVM, and a clock in local time. It gets 4096 MiB and 64 GiB unless told
otherwise, and no vsock. It is x86-64 only.

The Windows tools CD carries virtio's drivers and `autounattend.xml`, which
Windows Setup reads from the root of any drive:

1. Setup loads `viostor` and `NetKVM` for Windows 10 and 11 from the CD and
   adds them to the installed Windows. Without them it sees no disk.
2. It skips Windows 11's Secure Boot, TPM, memory and processor checks. The
   machine boots without Secure Boot, because its firmware has no Microsoft
   keys.
3. It wipes the machine's disk and lays it out as Windows does on a UEFI PC.
4. It offers a local account as well as a Microsoft one.
5. At first sign-in, `losos\setup.cmd` from the CD installs virtio-win's guest
   tools: the rest of virtio's drivers and the QEMU guest agent.

Setup still asks for the language, the product key or edition, and the
account. Answer the firmware's "Press any key to boot from CD" on the machine's
screen. If you miss it, the machine stops at the firmware boot menu, and
starting it again offers it again.

The Windows machine shows its whole desktop in virt-viewer. To run Windows apps
in their own windows, use [Windows app support](windows-apps.md), which
installs its own Windows in a rootless container. WinApps, which used to open a
Windows machine's apps, went away with that change.

### Other distributions

Most installers already have virtio drivers. To fit the installed system to
this desktop, run the Linux tools CD's `setup.sh` once, as root:

```sh
sudo sh /run/media/$USER/LOSOS_TOOLS/setup.sh
```

The script:

- Keeps the virtio disk, network and vsock drivers in the initramfs, through
  dracut, initramfs-tools or mkinitcpio.
- Installs and starts the QEMU guest agent and waypipe with apt, dnf, zypper or
  pacman.
- Runs a waypipe server over vsock for the user who ran it, as the LosOS guest
  does.
- Installs `losos-guest-run`.

After that the desktop lists and opens the machine's apps like a LosOS guest's,
framed in its colour. The socket is `losos-wayland`, not `wayland-0`, so a
desktop running on the machine's own screen keeps its socket.

> [!NOTE]
> The machines VM test (`nixos/tests/machines.nix`), under libvirt without KVM,
> defines a Windows machine from a stand-in CD with the drivers CD, a TPM and a
> screen, starts it with its swtpm, and removes it while keeping both CDs for
> other machines. Nobody has installed Windows or another distribution from
> these CDs yet.
