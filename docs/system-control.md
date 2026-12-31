# System control

There is no sudo, su or run0. An administrator changes the system with
`losos-system`, and the service does the work as its own user,
`losos-system`:

| Command | What it does |
| --- | --- |
| `losos-system start\|stop\|restart\|reload <unit>` | the same to a system unit; a bare name is a service |
| `losos-system update [--reboot]` | installs the newest version for the next boot (`systemd-sysupdate-update.service`), returns when that has ended, and reboots into it if asked and there was one |

That is all. It runs no command as root and opens no shell, so an
administrator's session, or malware that takes it over, can only start and
stop the image's units and install signed updates. A broken machine that needs
more gets a root shell from the boot menu, which needs someone physically at
the machine ([When something goes wrong](troubleshooting.md#no-one-can-administer-the-machine)).

`losos-system` asks `losos-systemd`, a service that the system bus starts on
the first call. It is `losos-system.service`, from
[losos-project/common](https://github.com/losos-project/common)
(`crates/system` and `modules/system-control`, which LosOS uses too), with
this image's settings in `nixos/modules/system-control.nix`. The daemon asks
polkit whether the caller is allowed. Starting `losos-schizo@on|off`,
`losos-store-tor@on|off` or `losos-adblock-encrypted-dns@…` from the session on the seat is allowed
without a password. Everything else asks an administrator, a member of
`wheel`, to authenticate as themselves, either in derisk's dialog, as
[polkit and `losos-system`](sign-in.md#polkit-and-losos-system) shows, or on
the terminal through `pkttyagent` when the session has no agent. The dialog
names that person, not root: homed users are not in `/etc/group`, so the
admin rule names a wheel member as `unix-user:` themselves. The answer
counts for a few minutes, only for the same kind of command typed in the same
terminal window. Only then does the daemon act, as `losos-system` and through
systemd, and the journal records who asked for what.

The `losos-system` user owns nothing and holds no capability. Everything it
may do comes from one polkit rule, which lets it manage units without asking,
with two exceptions:

- It never starts a unit that is a root shell: `debug-shell.service`, and the
  emergency and rescue shells. The recovery shell starts the debug shell from
  the kernel's command line instead, where polkit has no say. Nor does it start
  the factory reset, which Settings asks for on its own.
- It never stops or restarts the units that keep connections inside
  [schizo mode](schizo-mode.md) and the [VPN](vpn.md). Use `losos-schizo off`
  and `losos-vpn off`.

A second rule, evaluated last, refuses unit management to everyone else.
Without it an administrator could still `systemctl restart` a service, or use
the run0 that systemd itself carries, and become root without going through
`losos-system`. A third refuses, for the same reason, `pkexec` for everything
but GameMode's helpers, systemd's `machinectl`, `importctl` and `portablectl`,
changes to the system's own disks and mounts through udisks, and whole user
records through homed ([What is refused](privileges.md#what-is-refused)).
Root is never asked, so the system's own services and the test driver are
unaffected. Narrower rules placed before it still answer first, such as the one
in `nixos/modules/disk.nix` that lets an administrator ask for a factory reset
from Settings. [What needs elevated privileges](privileges.md) lists every
action that asks and how each one runs. Everything else polkit governs works as
before: your own account and removing someone else's through homed, the network
through NetworkManager, updates from Settings through `sysupdated`, and Flatpak.

The image's boot test, `nixos/tests/boot.nix`, runs `losos-system restart` as
root. It checks that the daemon runs as `losos-system`, that `losos-system
run` is not a command, and that the service cannot start the debug shell. It
also asks polkit what it says to the service and to an administrator about
managing units, both directly and through `losos-system`, and that the
person at the screen may start schizo mode and encrypted DNS without a
password.
