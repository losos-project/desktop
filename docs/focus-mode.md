# Focus mode

Focus mode pauses the desktop's background work while a game or heavy
creative app (3D, CAD, video, music) is open, or any window fills the
screen. File indexing, backups, the ad-block list fetch and similar jobs
stop using the processor and disk, and no update begins. For a game,
Ollama, the model behind Ask derisk, stops too and frees its memory.
Afterwards everything resumes where it stopped.

`nixos/modules/focus.nix` and `fullscreen.nix` set it up, and `losos-focus`
(`src/losos-focus`) does the work.

## What turns it on

[GameMode](https://github.com/FeralInteractive/gamemode) is the switch.
A program asks GameMode for focus while it runs, and GameMode turns focus
mode on for the first program and off when the last one exits. A program
asks in one of three ways:

- derisk asks for every window whose program's desktop entry is in the
  category `Game`, `3DGraphics`, `Engineering`, `AudioVideoEditing`,
  `Sequencer` or `Midi`. That covers games, Blender, FreeCAD, Kdenlive,
  Ardour and LMMS, for example.
- Many games ask by themselves. In Steam, set a game's launch options to
  `gamemoderun %command%`. Lutris and Heroic have a GameMode switch.
- Anything else runs under `gamemoderun`:

  ```console
  $ gamemoderun krita
  ```

`losos-focus start` and `losos-focus stop` turn it on and off by hand, and
`losos-focus status` says whether it is on.

While GameMode is on it also sets the processor to its fastest governor,
as it does on any Linux system. The screen still blanks and locks when
nobody touches the computer, unless the program itself asks it not to, as
video players and most games do.

## A fullscreen window

Any app's [fullscreen window](derisk-windows.md#fullscreen) turns focus mode on
after three seconds: one you pressed F11 in, a film, a presentation, a game in
Windows. It does not go through GameMode, so the processor keeps its governor.
Leaving fullscreen, searching or locking the screen turns it off at once.

Ollama stays up, since the window may be an app that asks it something. It frees
the memory of a model that nobody has asked for five minutes by itself.

Each one that has focus on holds it by name, `gamemode`, `fullscreen` or `hand`
(`losos-focus start --by NAME`), and work goes on when the last has let go. So a
game that leaves fullscreen keeps its focus.

## What waits

| Waits | How |
| --- | --- |
| Your file index, backups, the LosOS boxes browser, the active-user count, Danube's captive portal watch, the Mac downloads watch | frozen in your `background.slice` |
| The ad-block lists, the lists of Android, Windows and macOS apps, the search for a display's notch, Flathub's and FlatPark's catalogues, firmware metadata, log rotation, SSD trimming, Podman's cleanup | frozen in the system's `losos-background.slice` |
| The timers that start that work, and those of the PC's and the apps' updates | stopped, and started again afterwards |
| [Systems](guest-sleep.md) that nobody uses | asleep after one minute instead of five |
| Ollama, for a game | stopped, and started again afterwards. Its address stays taken, and says so |

Frozen work is held at the instruction it had reached, by the kernel's
cgroup freezer. It keeps its memory and resumes as if nothing happened.

An update that has begun finishes, in `updates.slice`, which gets the
processor and the disk only when nothing else wants them. Your own
downloads, calls, sound, notifications, what your phone sends, open apps
and systems in use go on as before.

systemd refuses to start anything in a frozen slice, so the timers stop
too, rather than fire and fail. Once started again, the update, backup
and ad-block timers run straight away if their time came meanwhile.
Starting one of those services by hand while focus mode is on fails
with "Cannot start frozen unit".

The desktop itself does not wait, since it draws the program's window.
It already costs next to nothing while nothing else on the screen
changes: mcsapi's compositor redraws only what changed.

## Logging out

Logging out turns focus mode off. GameMode and derisk end with your
session, so the system unit that holds focus,
`losos-focus@<you>.service` or `losos-fullscreen@<you>.service`, also
watches for your session to end, and nothing stays frozen until the next
boot.

With two people signed in, the system's work waits while either of them
is in focus mode.

## Who may turn it on

polkit lets the person signed in at the computer start and stop their
own `losos-focus@<name>.service` and `losos-fullscreen@<name>.service`
and no other unit. `losos-system`'s rule refuses every other systemd
action to anyone but the system service. GameMode's helpers that set the
processor governor and the split-lock slowdown are allowed to the same
person. Its GPU overclocking helper is not.