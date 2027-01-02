# The terminal's container

The [terminal](terminal.md) opens in a container of its own. A program you run
in it has your folders and the internet, but not your saved passwords, your SSH
keys, your other programs or your devices. So an installer script or a package
from npm that means harm can't read your browser's logins or start itself with
the desktop.

All terminal windows share the one container. It starts with the first window,
in about a twentieth of a second, and ends some seconds after the last program
in it.

![The terminal after "ls /" and "flatpak list --app", which lists the LosOS app](images/terminal-container.png)

## What is in it

| | In the container |
| --- | --- |
| Programs and `/etc` | the computer's, which nobody can change |
| Folders in your home, such as `Documents` | yours |
| Hidden files and folders, such as `.config` | its own |
| Files right in your home folder | its own |
| `/tmp`, other programs, their windows and buses | its own, or none |
| Internet and local network | yes |
| Servers on this computer | no |
| Graphics card, USB, `/dev/kvm`, sound | no |
| Drives and memory cards | no |

Programs with a window work. The desktop knows them as a sandboxed app's, so
they can't take a picture of the screen or read the clipboard behind your back.

A server that you start in the terminal, such as a website you work on, opens
in the browser at the same port on `127.0.0.1`. Other computers can't reach it.

### Its own hidden files

When the terminal opens for the first time it gets a copy of your settings for
the shell, Git, SSH and a few editors. After that the two are apart: what you
change in the terminal stays there. They are in
`~/.local/share/losos-terminal/home`. Delete `~/.local/share/losos-terminal`
to begin again.

Your SSH and GnuPG keys are not copied. Make a key for the terminal with
`ssh-keygen`, or copy one into that folder in Files. Every program in the
terminal can read it then.

What you make right in the home folder, as `git clone` does, is in the
container's own home, and a link in yours leads to it. A new folder that you
make in Files is in the terminal once its container has started again.

## The computer's commands

These commands work in the terminal as before, though they run outside of the
container:

| Command | At once | After you say yes |
| --- | --- | --- |
| `losos-system`, `losos-vpn`, `losos-schizo`, `losos-backup` and the rest of LosOS's own | what only tells something, such as `status` and `list` | everything else |
| `windows-app-support`, `android-app-support` and the other systems' | `status` | everything else |
| `flatpak` | `list`, `info`, `search`, `run` with only an app's name | `install`, `update`, `uninstall`, `run` with a file |
| `systemctl` | `status`, `list-units` | `start`, `stop`, `restart`, `enable`, `cat` |
| `journalctl` | | everything |
| `nmcli` | `device`, `connection` | connecting and disconnecting |
| `xdg-open` | web pages | files |

Before a command of the last column runs, a dialog shows the whole command
line. It is [the session's own prompt](portal-backends.md#the-questions), which
a program in the terminal can't answer.

Everything else is refused, `flatpak override` and `flatpak run --command`
among it: they would let a program out of the container. So is an option that
is not on the list. A command that is refused says so and ends with status 126.

A command starts in the folder you are in, if the computer has that folder. It
can't open files from the container's `/tmp`.

## A shell outside of it

Press Ctrl+Alt+F3 and log in there. That shell has everything you have.
Ctrl+Alt+F1 leads back to the desktop.

A terminal window that the desktop opens for a command of its own, such as a
[LosOS box's](losos-boxes.md), is not in the container.

## Settings

An image sets these in its NixOS configuration:

| Option | |
| --- | --- |
| `losos.terminal.contained` | `false` opens the shell on the computer itself |
| `losos.terminal.shared` | `"folders"`, or `"none"` of your home, or `"all"` of it, hidden files too |
| `losos.terminal.settings` | the hidden files that are copied the first time |
| `losos.terminal.programs` | the commands above, and what each may be asked |

A rule for a command is its words. `*` is any one word, `https://*` one that
begins so, `...` any more words, and `anything` is every command:

```nix
losos.terminal.programs.podman = {
  options = [ "--all" ];
  free = [ "ps" "images" ];
  asks = [ "run ..." ];
};
```

## How it works

`src/losos-terminal` is all of it. The container is made of Linux namespaces, as
[Flatpak apps'](flatpak-apps.md) are, with no container program and no image.
It is no virtual machine: a fault in the kernel would be a way out. Downloaded
apps and files, which need more than that, open in [one](app-machines.md).

- `losos-terminal.service`, a user service, starts the container and runs the
  computer's commands. The first shell starts it.
- The container's first program owns its mounts and its network. The shells are
  in a user namespace below that one, as you, with no rights over either.
- `pasta` gives it a network, and `waypipe` its windows.
- Each command in the table is a link to `losos-terminal` in
  `/run/wrappers/bin`, which is first on `PATH`. It sends its words and its
  open files through a socket. The service looks the command up in its list and
  runs the computer's own program, with nothing of the caller's environment but
  the language and the kind of terminal. Ctrl+C ends it.
- `less` and `$EDITOR` can start a shell, so a command that runs outside gets
  `cat` and nothing in their place.

`checks.x86_64-linux.terminal-container`
(`nixos/tests/terminal-container.nix`) tries the walls, the commands and
derisk's terminal in a VM.
