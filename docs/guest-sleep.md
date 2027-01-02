# Sleep for other systems

[Windows](windows-apps.md), [macOS](macos-apps.md), [Android](android-apps.md),
[Ubuntu and Fedora](linux-apps.md), PureDarwin and [Apple's other
systems](apple-systems.md) take gigabytes of memory each. One that nobody has
used for five minutes gives that back. Opening one of its apps wakes it.

While a game or a fullscreen window has [focus](focus-mode.md), one minute is enough
for a system that is back in seconds. Android and macOS, which are stopped rather
than frozen, keep their five.

## What counts as used

A system stays awake while one of these is true:

- an app of it has a window open here, or its own screen is open,
- it is being set up,
- an app is being installed in it, or a file handed to it,
- a document that was saved in it is on its way back ([Router](router.md)),
- it is at work: in the last five minutes it used more than half a processor,
  or wrote more than 100 MB. A download in Windows, or an update, is that.
  `journalctl --user -u losos-guest-sleep` says so, with how much it did.

A folder of the system that is open in Files does not count. The folder stays, and
looking into it wakes the system ([Router](router.md)).

So an app that goes on without a window and does little, such as a chat program in
Windows' notification area, sleeps with its system and gets no messages until
it is opened.

## What sleep does

| System | Asleep, it is | Opening an app takes |
| ------ | ------------- | -------------------- |
| Windows, Ubuntu, Fedora, PureDarwin, Apple's other systems | stopped where it was, with its memory in swap | seconds, while its memory comes back |
| Android | saved to the disk and off | seconds, from what was saved |
| macOS | shut down | a start of macOS |

The kernel freezes every process of the system at once (`cgroup.freeze`), and the
system goes on from there when it wakes. Its clock is right again at once. Its
memory goes to the swap partition, which is as large as this PC's memory and
encrypted with a key that nobody keeps ([Where the OS lives](layout.md)). It
goes around zswap, which would have kept it in memory.

macOS is shut down because it can take a pause of minutes for a fault of its own
and restart. The emulator already saves Android when it stops.

A system that could be frozen is shut down properly instead when

- swap has no room for it with a gigabyte to spare,
- swap is on a disk that turns, where waking would take minutes.

The app's page shows a system that sleeps as off, and **Start** wakes it.
**Stop** shuts it down properly, and so does signing out: each is woken for that
first.

## How it works

`losos-guest-sleep` (`src/losos-guest-sleep`) runs in each person's session as
the user unit `losos-guest-sleep` (`nixos/modules/guest-sleep.nix`), and looks at
their systems every half minute.

Whatever uses a system holds a shared lock on
`$XDG_RUNTIME_DIR/losos-guest-sleep/SYSTEM.used`. `app-windows` holds it while a
window is open. Other programs run under `losos-guest-sleep using SYSTEM
COMMAND`, which wakes the system and holds the lock until the command ends. Only
with the lock to itself does the watcher put a system to sleep, so nothing can
open an app halfway through that.

A system that is a user unit runs in a control group of its own inside that of the
unit (`DelegateSubgroup=guest`), and only that is frozen. systemd starts the
commands that stop a unit inside the unit's group, and waits for them to start: in a
frozen group that would hold up the whole user manager.

Memory is pushed out 256 MB at a time and for a third of the time at most, as
systemd-oomd ends programs in a session that waits for memory for long.

```sh
losos-guest-sleep wake            # wakes all of them
losos-guest-sleep wake windows    # or one
journalctl --user -u losos-guest-sleep
```

## Testing

`nixos/tests/guest-sleep.nix` puts stand-ins that hold memory to sleep, with the
image's own Podman, systemd and kernel. `tools/windows-slim-test/run` does it with a
real Windows ([Testing](windows-apps.md#testing)).
