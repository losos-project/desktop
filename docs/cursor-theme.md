# The cursor theme

The pointer is [Phinger cursors](https://github.com/phisch/phinger-cursors).
The default is the light variant, which reads on derisk's dark page, and the
light theme names the dark variant. A theme file's `[icons] cursor = "..."` names any other theme on the XDG icon path.

The hand over links and buttons is Phinger's middle finger. Phinger draws
both that and a pointing hand, and a cursor theme answers to three names for
the same shape: `pointer`, which is the CSS name and the one Wayland clients
ask the compositor for, `pointing_hand`, which Qt asks for, and `hand2`,
which X11 apps ask for. `nixos/pkgs/losos-phinger-cursors.nix` is nixpkgs'
`phinger-cursors` with those three pointed at `middle_finger` in all four
variants (light, dark and their left-handed twins). Nothing else in the theme
changes, and the themes keep their names, so a theme file that names
`phinger-cursors-dark` gets the same hand.

![The arrow, the hand over a link and the text beam in Adwaita, above the same three in Phinger, where the hand is the middle finger](images/cursor-theme.png)

## Where the name comes from

- **The pointer on screen.** derisk's compositor draws it for the login
  screen, the shell's own chrome and every Wayland client, and reads
  `XCURSOR_THEME` once, when it starts. `nixos/modules/desktop.nix` sets it
  to `phinger-cursors-light` for the whole system, and PAM puts it in the
  greeter's and the session's environment. A client that sets its own cursor
  image keeps it.
- **Apps derisk launches** get the cursor theme the active derisk theme
  names, through `XCURSOR_THEME` and `XCURSOR_SIZE` in their environment and
  `gtk-cursor-theme-name` in the GTK settings it publishes. GTK prefers
  GSettings to those settings, so derisk also writes `cursor-theme` there
  with `dconf`, which Flatpak apps read through the GTK portal, and puts
  `XCURSOR_THEME` in the user manager's environment, as it does for the icon
  theme ([One icon theme](icon-theme.md)).

> [!NOTE]
> A theme is a directory of files on the icon path, so a user can drop their
> own into `~/.local/share/icons` and name it. Keeping the arrow and changing
> only the hand is a theme that `Inherits=phinger-cursors-light` and has its
> own `cursors/pointer`.
