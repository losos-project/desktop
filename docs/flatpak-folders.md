# Folders for Flatpak apps

No Flatpak app here sees your files by itself
([The Flatpak sandbox](flatpak-sandbox.md#permissions)). Most need nothing
more than the file dialog. Some were published to work with your folders, such
as a music player that lists what is in Music. Such an app asks you the first
time it opens one:

![The question: Let VLC media player open your Music folder? It can read, change and delete every file in this folder. The buttons are Don't Allow and Allow.](images/flatpak-folders-question.png)

Your answer holds for that app and that folder. The app sees which folders you
have before you answer, and nothing of what is in them.

- **Allow**: the app has the folder from then on.
- **Don't Allow**: the app gets "permission denied", then and later.
- If you close the dialog, the app is refused until you start it again.

The app waits for your answer, so its window may not react until then. An app
has one question open at a time. If you end the app, its question closes.
An app that the desktop opened [ahead of time](flatpak-apps.md#apps-that-wait-for-you)
asks when you open it, and not before.

## Which folders

| The app asks for | It has to ask you for |
| --- | --- |
| `home` or `host` | each folder in your home that is not hidden |
| `xdg-music`, `xdg-documents` and so on | that folder |
| `~/Projects`, `xdg-music/old` | that folder, and it sees no others |
| anything with `:ro` | the same, only to read it |
| hidden folders and files, drives, folders of the system | never there: use the file dialog |

A folder you gave the app yourself needs no question:

```bash
flatpak override --user --filesystem=xdg-music org.example.Player
```

## Changing an answer

```bash
flatpak permissions losos-folders                                # what you answered
flatpak permission-set losos-folders Music org.example.Player no
flatpak permission-remove losos-folders Music org.example.Player # asks again
```

It counts at once, for files the app has open too.

## How it works

`losos-folders` (`src/losos-folders`) runs for each person who is signed in,
as the user service `losos-folders.service`. It is a FUSE file system: a
program the kernel asks for each file.

1. It has a folder for each app, at `by-app/<app>` in
   `$XDG_RUNTIME_DIR/losos-folders`. In it are the folders the app's
   permissions name, without the ones you gave it already.
2. The patched Flatpak (`nixos/patches/flatpak-sandbox.patch`) puts them in
   the app's home when it starts. Bubblewrap itself is not changed.
3. When the app opens one, the kernel's request waits in `losos-folders`,
   which looks for your answer in the desktop's permission store. If there is
   none, it calls the portal backend's `AccessDialog`. On a PC that dialog is
   drawn in [the portal machine](portal-machine.md), like a file dialog.
4. After a yes, it opens files for the app, as you. It walks to them one name
   at a time and never through a link, so an app cannot swap a folder for a
   link to somewhere else.

`losos-folders` asks only for a program that runs in the app the folder is
for, which it sees from the `/.flatpak-info` Flatpak gives each app.

If the service is not running, apps start with their own home and none of your
folders.

## What does not ask

- **Files over the file dialog** and files you open with an app go through
  the document portal, as before.
- **The microphone, the camera, screenshots and the location** have portals
  with their own questions. An app with the PulseAudio permission plays and
  records without one.
- **The screen, the graphics card and the network** have no question. They
  are permissions you can take from an app in Settings › Privacy.
- **An app in [a container](app-machines.md)**, as with a downloaded file, does
  not have these folders.
- **Handing a file from such a folder to a portal** does not work: the portal
  compares it with the file on your disk, and it is not the same one.

## Testing

`nixos/tests/flatpak-folders.nix` tries each answer, taking one back, and
ending an app while it waits. A stand-in gives the answers there.
