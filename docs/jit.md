# Machine code made while a program runs

Most programs bring all their machine code with them. Some make more while
they run, with a just-in-time compiler (JIT): browsers for the JavaScript on a
page, Java for its own programs. Memory that a program can first write and
then run is also what an attacker needs to run code of their own in a program
with a fault in it.

LosOS refuses such memory to everything except browsers, Java and Electron,
and to what [the list below](#what-else-may) names.

## How it is refused

- **The kernel** refuses memory that can be written and run at once, and
  refuses to make memory runnable later (`PR_SET_MDWE`). A program passes this
  on to all it starts, and nothing can undo it.
- **A rule on system calls** refuses to map a file as shared and runnable. That
  would be the way around the first: the same file mapped twice, once to write
  and once to run. For 32-bit code, which Wine and Steam have, only the
  kernel's part holds.

A program's own code and its libraries are files that it maps privately, and
load as before.

## Apps

The image's Flatpak refuses it to every app that `flatpak run` does not pass
`--allow=jit` for (`nixos/patches/flatpak-jit.patch`,
`nixos/patches/petronell-carnuntum/no-jit.patch`). The
[launcher](flatpak-apps.md) decides that for each app at each start, by what is
in the app (`src/losos-app-machine/src/jit.rs`), and for other apps by a list:

| May | How the launcher knows |
| --- | --- |
| Browsers | an entry of the app's in the menu has the category `WebBrowser` |
| Java | it brings `libjvm.so` |
| Electron, and others made of Chromium's code | it brings Chromium's prepared JavaScript, `v8_context_snapshot.bin` or `snapshot_blob.bin` |
| Apps made of Firefox's code, such as Thunderbird | they bring `libxul.so` |
| Apps that were found to need it | a file in `nixos/flatpak-exceptions` says so |

CI finds those. It opens the most popular apps, and the ones that fail again
without the block. A coding agent says of emulators and of apps with .NET, Mono or Wine whether
they need it ([how](app-trial.md#fixing-what-it-finds)). It proposes each file
in a pull request, and a person merges it.

LibreOffice brings Java for its databases, and so may too. Apps with Qt's
WebEngine bring Chromium's files as well, but can do without, and may not.

An app's own request for it counts for nothing. Yours does:

- **Settings > Privacy**, on the app's page, has **Just-in-time compiler
  (JIT)** under **Advanced**. It is on for the apps above.
- `flatpak override --user --allow=jit <app>` does the same, and
  `--disallow=jit` takes it from an app, a browser included.
- `flatpak run --allow=jit <app>` is for one start.

### Apps that need it switched on

Most engines run without, only slower, and the launcher and the
[hardened runtimes](flatpak-remote.md#the-hardened-runtimes) tell them to:

| Engine | What happens without it |
| --- | --- |
| WebKitGTK, Qt Quick, PCRE | they notice by themselves and interpret |
| GNOME's apps in JavaScript | they interpret. The runtime switches the compiler off before it starts (`nixos/pkgs/flatpak/no-jit.c`) |
| LuaJIT as a library | it interprets, by the same file |
| Node.js, Qt's WebEngine | they interpret, without WebAssembly (`--jitless`) |
| GStreamer's filters, Guile | they use their slower code |
| OpenGL without a graphics card | Mesa's softpipe draws, at about a sixth of llvmpipe's speed |
| Vulkan without a graphics card | there is none |

These do not start without it, or not fully. Switch it on for one that has no
exception yet:

- .NET and Mono.
- Wine and Proton, such as in Bottles and Lutris, and Steam.
- Emulators of other consoles and computers that translate code.
- LuaJIT where it is built into a program, and not a library of its own.
- An app that downloads its browser engine, Java or Electron only once it
  runs, as the launcher looks at what was installed.
- An app on a runtime that LosOS does not publish, if it is one of GNOME's in
  JavaScript.

## derisk's own apps

They draw with the graphics card and make no code. On a computer without one,
or for an app that Settings keeps off the card, Mesa draws on the processor and
makes code to do so, and the app may then. The desktop in a window,
`org.derisk.Shell`, always may: its plugins are WebAssembly.

## Services

`nixos/modules/no-jit.nix` sets `MemoryDenyWriteExecute=yes` for every service
of the system and of each person, also one that a package adds later. Services
that may are in the same file, each with its reason.

## What else may

Everything here is an exception beyond browsers, Java and Electron:

- **The desktop itself**: the compositor, the login, lock and setup screens
  and the portals' dialogs. [They draw on the processor](rendering.md), with
  llvmpipe, which makes machine code for it. Mesa's other way to do so takes
  six times as long for a frame.
- **Programs you start yourself** in the terminal, in a container of Podman's
  or on the text console. What starts them may, as the block could not be
  undone for a browser started from there.
- **Android, Windows, macOS and Linux systems.** What runs in them is up to
  their own kernel. QEMU itself translates code where the computer has no
  KVM, and always for Apple Silicon's macOS. The system's own machines, such
  as the one for the network card, may only on a computer without KVM.
- **The kernel's own compiler for BPF.** Only root can load programs into it.

[Danube](danube.md)'s JavaScript compiler is off on its own account.

## Testing

- `flatpak-sandbox` tries each way to such memory from inside an app, with and
  without the switch.
- `flatpak-apps` has the launcher recognise a browser.
- `flatpak-no-jit` runs GNOME's JavaScript engine and LuaJIT without it.
- `no-jit` starts services that ask for it.
- [The trial of Flathub's apps](app-trial.md) opens an app that fails again
  with the block left out, and names it in its report.
