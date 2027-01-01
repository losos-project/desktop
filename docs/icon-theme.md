# One icon theme

Every app draws its icons from the icon theme that derisk's theme names.
The default is Papirus-Dark or Papirus, and Settings, Appearance changes
it. derisk tells every toolkit the name through the setting that toolkit
already reads. An application can still set another name afterwards. The
toolkits are nixpkgs' builds.

![derisk's command palette listing apps with Papirus-Dark icons, from Files and Settings to the terminal](images/icon-theme-palette.png)

derisk hands the name to every toolkit through the channel each one already
reads, in `src/theme.rs`:

- **GTK 3 and 4** read `gtk-icon-theme-name` from `settings.ini` on the XDG
  config path, which derisk publishes, but prefer GSettings'
  `org.gnome.desktop.interface icon-theme` whenever the GNOME schemas are
  installed, as they are for any app nixpkgs wraps, and GTK 4 asks the settings
  portal, which answers from there. So derisk also writes
  that key with `dconf`, which `programs.dconf` in
  `nixos/modules/desktop-services.nix` provides. Without it GSettings answers with its
  default, Adwaita, and GTK apps used to ignore derisk's theme. Running apps
  follow a change.
- **Qt 5 and 6** ask their platform theme. In a session that is neither
  GNOME nor Plasma, the platform theme names no icon theme, so Qt apps used
  to have only hicolor's few icons. Both versions read
  `QT_QPA_SYSTEM_ICON_THEME` first. derisk sets it for every app it launches,
  and in the environment of the user manager and of D-Bus activation. A
  running Qt app keeps the theme it started with.
- **Flatpak apps** see the host's icon themes at `/run/host/share/icons`,
  where nixpkgs' flatpak binds `/run/current-system/sw/share/icons`. Their
  GTK asks the settings portal for the name, and the GTK backend answers
  from the same GSettings key.

## Files

Everywhere derisk shows a file, the file has the icon theme's picture for its
type, in its colours: in Files, in the command palette, in the Agent's code and
artifacts, on the Store's page for a package, and beside the name in Text Editor
and Image Viewer. A folder in a list has the theme's folder.

The name says the type. derisk has no list of extensions: it reads the shared
MIME database under `/usr/share/mime` and the person's `~/.local/share/mime`,
so an app that adds a type adds its icon too. A type without a picture has the
one of its family, such as any text, and then the one of any file.

In derisk, `FileTypes` in `derisk-icons` knows the types, and a window draws the
icon with `Glyphs::file` of `derisk-gpui-kit`. An app in a Flatpak sees only
what is in its package, so `packaging/flatpak/icons.nix` puts the icons and the
database in every app that shows files.

## Other apps

An app that loads an image file or resource by path gets that image.
Chromium and Electron draw their own UI icons that way and use GTK for
file icons and the file chooser. Flatpak apps run on their runtime's GTK
and Qt. KDE runtime apps, which carry Breeze and never read
`QT_QPA_SYSTEM_ICON_THEME` from the host, keep Breeze.
