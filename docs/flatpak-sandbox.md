# The Flatpak sandbox

Flatpak runs each app in a sandbox made with
[bubblewrap](https://github.com/containers/bubblewrap). It uses the host's
kernel, so what the app may ask of that kernel matters, and so do the
permissions the app was published with. This image tightens both, for every
app, without a setting to turn on. An app gets the sandbox wherever Flatpak
runs it: on the host, or [in a container](app-machines.md) with a downloaded
file.

`nixos/pkgs/flatpak-hardened.nix` builds Flatpak with
`nixos/patches/flatpak-sandbox.patch`, `nixos/patches/flatpak-jit.patch` and
`nixos/patches/flatpak-oci-registry.patch` (for
[the LosOS remote](flatpak-remote.md)), and
`nixos/pkgs/bubblewrap-hardened.nix` builds bubblewrap with
[Petronell-Carnuntum](#petronell-carnuntum), the patches in
`nixos/patches/petronell-carnuntum`. `nixos/modules/flatpak-sandbox.nix` has
the permissions and the limits.

## The version

The image has nixpkgs' Flatpak, 1.18.6 or newer. 1.18.6 closes a way out of
the sandbox through Flatpak's own portal
([CVE-2026-133845](https://github.com/flatpak/flatpak/security/advisories/GHSA-5jrj-948r-2wx6))
and one to a file that runs as root
([CVE-2026-133842](https://github.com/flatpak/flatpak/security/advisories/GHSA-p4mw-6jfq-r82r)).

## System calls

Flatpak refuses a list of system calls. The patch adds these, which apps do
without and which kernel exploits have often used:

| Refused | What it is for |
| --- | --- |
| `io_uring_setup`, `io_uring_enter`, `io_uring_register` | input and output in batches, past the rules on single calls |
| `userfaultfd` | a program that handles its own page faults, used to stop the kernel half way |
| `bpf` | loading programs into the kernel |
| `fanotify_init`, `open_by_handle_at` | watching and opening files without their path |
| `open_tree_attr`, `quotactl_fd`, `set_mempolicy_home_node` | newer forms of calls Flatpak refuses already |
| `ioctl` with `TIOCSETD` | loading a terminal driver |
| `process_vm_writev`, `pidfd_getfd` | changing another program's memory and taking its open files |

An app gets the last row back with Flatpak's `--devel` or `--allow=devel`,
as it does `ptrace`. `io_uring` and `userfaultfd` say that the kernel does
not have them, which programs handle by doing without. `process_vm_readv`
stays, as Android's runtime reads its own code with it and ends when it
cannot, NewPipe among its apps. It reaches only programs in the same sandbox.

## Sockets

An app with the network has TCP, UDP, ICMP and Multipath TCP. Other
protocols, such as SCTP, DCCP and UDP-Lite, would load kernel modules few
people use. Of the kernel's own sockets, an app has the ones that list
network interfaces and devices, and not the firewall's or the one that lists
every program's connections.

An app with the network also shares the host's abstract sockets. These have
no file, so no folder permission keeps anyone out. Flatpak now starts the
sandbox under a [Landlock](https://docs.kernel.org/userspace-api/landlock.html)
rule that lets an app connect only to the abstract sockets its own sandbox
made. If the kernel has Landlock and the rule cannot be set, the app does not
start.

X11 has an abstract socket too, and an X11 app that is refused there does not
try the other one. So Xwayland does not make it in this image
(`nixos/pkgs/default.nix`).

## Petronell-Carnuntum

Petronell-Carnuntum is the name of the image's patches to bubblewrap, the
program that mounts the files an app has and then starts it. The name is that
of the town in Austria, near Bratislava, where the Roman city of Carnuntum
stood. The four patches add an option each, and Flatpak uses all of them.
Other programs' bubblewrap stays as it was. `flatpak --version` names the
patches too, but Flatpak does not tell the servers it downloads from.

- **`--close-dirs`.** An app inherits what the program that started Flatpak
  had open. From an open folder it can go to any other file of yours, past
  the sandbox. Bubblewrap closes open folders before the app starts. Open
  files, pipes and sockets still reach it.
- **`--landlock`.** Once everything is mounted, Landlock lets the app open only
  what is in its sandbox, however it got there. A file you passed to it, such
  as with `<`, it may open again only for what you opened it for. The app also
  cannot change a mount, or look into the program that started it, which has
  process number 1. Opening a file takes about 0.3 µs longer. A kernel without
  Landlock leaves this out.
- **`--mask-proc`.** `cmdline`, `config.gz`, `interrupts`, `kallsyms`,
  `key-users`, `keys` and `softirqs` in `/proc` are empty. They describe your
  computer and its kernel, and no app needs them.
- **`--no-jit`.** The app gets no memory that it can write and then run. Flatpak
  leaves it out for [browsers, Java and Electron](jit.md), and for an app you
  allow it.

## Permissions

`/etc/flatpak/overrides/global` changes what every app asks for. Flatpak
reads that folder only here: the patch adds it, below the overrides of the
computer and of the person.

- **Files.** No app sees your files, whatever it asks for. It has files you
  open with it or pick in a file dialog, and
  [asks you](flatpak-folders.md) before it opens one of your folders. Its home
  folder is `~/.var/app/<app>/home`, so what it writes there stays, out of
  your way. Flatpak's own folders `config`, `data` and `cache` are beside it
  and not in it: some apps look for a `data` where they start, and end when it
  is not theirs. The app sees `~/.var/app/<app>/home` itself as empty, as one
  that watches its home for changes would otherwise find that home in it again
  and again. What every app may read is derisk's [themes](themes.md) and this
  handbook, so that any browser can show it.
- **The buses.** An app talks to the services its permissions name, and never
  to the whole session or system bus.
- **Ways out.** `org.freedesktop.Flatpak` starts programs on the host,
  `org.freedesktop.systemd1` does so too, `org.freedesktop.secrets` has every
  app's passwords, and `org.freedesktop.impl.portal.PermissionStore` has the
  answers you gave. No app gets any of them. Apps keep passwords with a key
  from the secret portal instead.
- **Keys.** The SSH and GnuPG agents are out of reach.

Some apps need some of it, such as the desktop's own file manager. The image
gives it to them in `/etc/flatpak/overrides/<remote>/<app>`, which counts for
an app from the computer's remote of that name. For an app you installed only
for yourself, your remote has to have the same address too. An app by the same
ID from elsewhere gets nothing from it.

What you give one app wins over this:

```bash
flatpak override --user --filesystem=xdg-music org.example.Player   # your music
flatpak override --user --filesystem=home org.example.Editor        # all your files
flatpak override --user --reset org.example.Editor                  # back to the above
```

## Limits

An app may have 8192 processes and threads. Above three quarters of the
memory the kernel slows the app down and takes memory back from it, before the
computer runs out.

## What it does not do

- The app and the host share a kernel. A hole in a system call that apps need
  is still a way out, which [a downloaded file's container](app-machines.md) is not.
- An app with Flatpak's `multiarch` permission, such as Steam or Wine, runs
  32-bit code, and Flatpak cannot apply the rules on sockets to it. The rules
  on the other system calls hold.
- An app with the network sees the host's connections in `/proc/net`, with
  their addresses but not the programs they belong to.
- There is no AppArmor or SELinux profile. The sandbox has the app's mounts,
  processes and permissions already, and one profile for all apps would have
  to allow what any of them needs.
- An app reaches the graphics card's driver, unless you
  [took the card away](flatpak-apps.md#what-the-app-does-not-get).
- What listens on the host, its sound and its other services are
  [kept away by the launcher](flatpak-apps.md), around this sandbox.

## Testing

`nixos/tests/flatpak-sandbox.nix` installs a small app that asks for the
network, your home folder and the session bus, and checks each rule above
from inside it.
