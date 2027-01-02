# Packages

Open a package in Files, or in any app that can open a file with another
program, and the [Store](store.md) shows what it is and which system it is for.
It goes there when you press the button. It is never opened on this desktop
itself.

![The Store showing trail-notes.deb. It says that this is a package for Debian or Ubuntu, that it stays in Ubuntu, and has a button that sets Ubuntu up](images/packages-store.png)

| Package | Opens in | What happens there |
| ------- | -------- | ------------------ |
| `.exe`, `.msi`, `.msix`, `.appx` and their bundles | [Windows](windows-apps.md) | it opens, as with a double click |
| `.apk` | [Android](android-apps.md) | it is installed, and the app opens |
| `.ipa` | [iOS, or iPadOS](apple-systems.md) if you have only that | it is installed, and the screen opens |
| `.ipa` for Apple TV | [tvOS](apple-systems.md) | it is installed, and the screen opens |
| `.dmg`, `.pkg`, `.mpkg`, and an `.app` in a `.zip` | [macOS](macos-apps.md) | it opens, as with a double click |
| `.deb` | [Ubuntu](linux-apps.md) | it is installed, and is in the app grid |
| `.rpm` | [Fedora](linux-apps.md) | it is installed, and is in the app grid |
| `.flatpak`, and `.flatpakref` from an app | [Flatpak](flatpak-apps.md) | it is installed, and is in the app grid |
| `.iso` or `.img` of an installer's disc | Windows or macOS | the disc opens there, and its installer starts |
| an archive with one of these in it | the system of what is in it | Windows gets it whole, and the others the package alone |

A system that is not set up yet is set up first, and one that is off starts.
The Store says so, and the package opens when the system is ready. That can
take an hour, and you can go on working: a notification says that it is
starting, and another one, which stays until you close it, if it fails. A
`.flatpakref` that you open in Files goes to the [Store](store.md).

What the package is, LosOS tells from what is in the file, not from its name.
A Windows program that is called `holiday.jpg` is a Windows program, and the
Store says so.

## Discs and archives

LosOS looks at the names in an archive or a disc file to tell what it is for,
up to one folder deep. It doesn't mount the disc file: `losos-package-kinds`
reads its list of files (ISO 9660, Joliet and UDF) as it reads any other file.
`bsdtar` lists archives other than zips, in a sandbox that has nothing but the
archive.

An installer such as Office's needs the rest of its disc. The `.iso` goes to
Windows whole, which mounts it and starts what the disc names in `autorun.inf`,
or else its `setup.exe`. If you open `setup.exe` on a disc that is mounted
here, LosOS copies the whole disc to Downloads in Windows first. In a folder of
your home, Windows sees the files beside the installer already. In Downloads,
or in your home folder itself, only the installer goes.

An archive or a disc with packages for several systems is for the first of
these: Flatpak, Ubuntu, Fedora, Android, iOS, Windows, macOS.

## What does not open

The Store says what the file is and why it doesn't open:

- an AppImage or a Snap. The Store may have the app,
- a part of a Windows program (`.dll`), a driver, and a program for DOS or for
  ARM processors,
- an Android app in several files (`.xapk`, `.apks`, `.apkm`),
- a disc that installs a whole system, such as Windows' own. It needs
  [a machine of its own](hypervisor.md#machines-from-an-installer-cd),
- Mac apps, when you have chosen PureDarwin and not macOS,
- a system that this computer can't run, such as Windows without KVM.

## What the package can reach

It can do what any app in that system can.

- **Windows** has your home folder as a network drive, so a program there can
  read and change your files. The Store says so.
- **Android, iOS, iPadOS, tvOS, macOS, Ubuntu and Fedora** don't have your
  files.
- **Flatpak** apps run in [a sandbox](flatpak-sandbox.md) that
  [asks you](flatpak-folders.md) before it opens your folders.

LosOS doesn't check packages for harm. The button is there so that nothing is
installed that you didn't choose.

## For app developers

An app asks through D-Bus, on the session bus. An app in Flatpak's sandbox
needs no permission for it.

An app in [a container](app-machines.md), which is one that was installed from
a file or that opens a downloaded file, can't ask: the package would have to
leave the container as an open file. `OpenFile` fails there with
`org.freedesktop.DBus.Error.NotSupported`, and nobody is asked.

| | |
| --- | --- |
| Name | `org.freedesktop.portal.losos.Packages` |
| Object | `/org/freedesktop/portal/losos/Packages` |
| Interface | `org.freedesktop.portal.losos.Packages` |
| Method | `OpenFile(s parent_window, h file, a{sv} options) → o handle` |
| Property | `version` (`u`), now 1 |

It works like the methods of
[the other portals](https://flatpak.github.io/xdg-desktop-portal/docs/requests.html).
`file` is a file you have open for reading. The one option is `handle_token`.
The answer is the signal `Response` of the request at `handle`, and `Close`
there takes the request back until the person has answered.

| Response | Results |
| -------- | ------- |
| 0 | `system` (`s`): where it opened, such as `Android` |
| 1 | `reason` (`s`): `refused` |
| 2 | `reason` (`s`): `unsupported`, `busy` or `failed` |

An app can have one question open at a time. Another request gets `busy`
until the person has answered. The question names the app by what Flatpak says
it is, which the app can't change. An app only gets the word for the reason:
which systems you have, and why one failed, is told to you alone.

An app that uses the `OpenURI` portal, as most toolkits do, opens the Store
without knowing of this portal.

From a terminal, `losos-packages open FILE...` asks for files,
`losos-packages type FILE` says what a package is, and
`losos-packages about FILE` which system it is for, as JSON.
`losos-packages install FILE` is what the Store's button runs. It asks nothing,
and the terminal's own container can't run it.

## How it works

`losos-packages` (`src/losos-packages`) is a user service that D-Bus starts at
the first request (`nixos/modules/packages.nix`).

1. It reads the start of the file, and the names in it if it is an archive or
   a disc, and unpacks nothing.
2. It calls the portal backend's `AccessDialog`, and the session asks you in
   [its own prompt](portal-backends.md#the-questions).
3. After a yes it copies the file into a folder of its own in
   `~/.cache/losos-packages`, so that the app can't change it any more, and
   checks that the copy is still the same kind.
4. It sets up or starts the system with that system's own command, such as
   `windows-app-support`, waits, and hands the copy over. Then the copy is
   removed.

For the Store, `losos-packages install` does steps 3 and 4 in a unit of its
own, which goes on when the Store is closed.

Files asks for a file's type with `xdg-mime`, which knows neither a Windows
app package nor a Mac app from another zip. `losos-packages` brings a
`mimetype` program that `xdg-mime` asks first.

## Testing

`nixos/tests/packages.nix` opens each kind of package as Files does, and one
from an app in Flatpak's sandbox. It also hands over an installer from a
mounted disc. Windows, Android, macOS, Ubuntu and Fedora
are stand-ins there, and iOS runs a program of our own in place of Apple's.
