# Router

A file opens in the app that is for it, wherever that app is: on this desktop,
or in [Windows](windows-apps.md), [macOS](macos-apps.md) or
[Ubuntu and Fedora](linux-apps.md). A Word document opens in LibreOffice, or in
Word if you have that in Windows. What you save there is saved in the file you
opened.

`losos-router` does this for Files, for `xdg-open` and for apps that ask the
desktop to open a file.

## Which app opens a file

![The Open with dialog in Files for Trip to the Skagit.md: Text Editor, and a switch that says "Always open such files with it"](images/open-with.png)

1. The one you chose. In Files, select a file, press **Open with**, and turn
   on **Always open such files with it**.
2. The one LosOS comes with. Markdown and text open in the Text Editor.
3. An app of this desktop that says it opens such files.
4. An app of another system that does.

An app that is made for the type comes before one that opens any text. The
type is told by the file's name, by what is in it if it is
[a package](packages.md), and by `file` if the name says nothing.

Packages, installers' discs and archives with a package in them open in
[the Store](store.md#opening-a-package), which hands them to the system they
are for. The image of any other disc opens as
[a folder in Files](files-machine.md#discs).

Your choices are in `~/.config/mimeapps.list`, where every desktop program
looks for them.

The apps of the other systems are listed with the files they open: Windows'
from its registry, macOS' and PureDarwin's from each app's `Info.plist`, and
Ubuntu's and Fedora's from their desktop entries. Android's apps and Apple's
other systems take no files yet.

## Saving in another system

Windows has your home folder as a network drive, so its app opens the file
itself. For every other system, and for a file outside your home, Router puts a
copy into the system, in `.losos-router` in the home folder there, and looks at
it every second. When you save, the copy replaces your file in one step, so a
program that reads it never finds half of it.

If your file was changed here as well in the meantime, neither is lost. What
you saved in Ubuntu is put beside it, as `report (from Ubuntu).docx`, and a
notification says so.

A document is watched until its app ends in Ubuntu and Fedora. The other
systems don't tell when an app ends, so there it is watched until you sign out.

## Files of the other systems {#files}

Files lists every system you have set up under your drives. Click one and its
whole disk opens as a folder, and the system starts if it is off. An app here
can open a file in there, and the system's own apps can too.

| System | Where its files are |
| ------ | ------------------- |
| Windows, macOS, PureDarwin, Android, Ubuntu, Fedora | in its machine, shown in `$XDG_RUNTIME_DIR/losos-router/files` while it is open |
| iOS, iPadOS, tvOS, watchOS, HomeView, macOS 27 | in your home folder, in `~/.local/share/ios-app-support/root` and the like |
| Flatpak apps | `~/.var/app` |
| Apps you downloaded | `~/.local/share/losos-app-machine` |
| The terminal | `~/.local/share/losos-terminal/home` |

You can do there what the person of that system can: your own files, and
reading most of the rest. A system's program that can become root is no way to
do more from here.

Nothing in such a folder runs on this desktop, and no link in it leads out of
it. Linux would follow a link to `/etc/passwd` in Ubuntu to this PC's own file,
so the folder is mounted with links that aren't followed, and Files works out
where they lead in that system.

## Commands

| | |
| --- | --- |
| `losos-router open [--with APP] [--always] FILE...` | open files |
| `losos-router apps FILE` | the file's type, and the apps that open it, best first |
| `losos-router default TYPE APP` | have an app open a type from now on |
| `losos-router systems` | the places with files, and their folders if they are open |
| `losos-router files SYSTEM` | open a system's files, and print the folder |
| `losos-router put SYSTEM PATH` | copy a file or a folder into a system's Downloads, and print its path there |
| `losos-router close SYSTEM` | end the connection to a system's files, before it sleeps |
| `losos-router busy SYSTEM` | succeeds while something saved there is on its way back |

## How it works

- `src/losos-router` is the program. It starts each app in a unit of its own,
  so that the app doesn't end with whatever asked for it.
- `src/app-windows/files` is a small SFTP server, version 3, in every system's
  app server. A connection that asks for the files speaks nothing but SFTP from
  then on ([App windows](app-windows.md)), and `windows-app-support files`, and
  the like, passes it to standard input and output. Android has no such server,
  so `serve-files` is put there with `adb`.
- `losos-router-files@SYSTEM.service` (`nixos/modules/router.nix`) runs `sshfs`
  on that. `losos-router close` ends the connection before a system is put to
  [sleep](guest-sleep.md), and leaves the folder. sshfs connects again when
  somebody looks into it, and that wakes the system.
- Entries of guest apps that open files run `losos-router in SYSTEM APP FILE`
  (`src/app-windows/entries`). Router reaches a system only through its own
  program, such as `SYSTEM-app-support`. The entries of a guest shown with any
  other command, such as a Mac elsewhere on the network, run that command and
  take no file.

## Testing

`src/app-windows/files/tests` asks the server with OpenSSH's own `sftp`.
`nixos/tests/router.nix` opens files with stand-ins for Ubuntu and Windows
around the real server, saves in them, and kills it half way.
