# derisk from its Flatpak

LosOS starts derisk from `org.derisk.Shell`, [derisk's
Flatpak](flatpak-remote.md#derisk), which is updated without a new image. This
is what comes from it:

- the session: the compositor, the top bar, the search and the windows
- the lock screen
- the login screen
- the portal backend, on the computer and in [the portal
  machine](portal-machine.md)
- `derisk` in a terminal
- the display manager, which checks passwords, and the first-boot setup. Both run
  as root.

The image has a copy of all of it, for when there is no Flatpak that works.

An update is used from the PC's next start on. Until then, the version that
runs stays, and Flatpak keeps its files. Only `flatpak repair`, as root, removes
them anyway: programs that are open then can end, and new ones are the image's.

## Outside the sandbox

A login screen and a session need PAM, the display and the input devices, which
no sandbox gives. So these programs run as the image's do, and Flatpak only
delivers them.

`losos-derisk.service` mounts the Flatpak's files at `/app`, read-only, before
the login screen starts. The programs look for their own libraries there. They
still load the image's PAM modules, name service and graphics drivers.

This means that whoever can sign derisk's Flatpaks can run programs on the PC
as root, and can read the password typed at the login screen. [Whom LosOS
trusts](trust.md) says who that is.

## When the image's copy is used

At the PC's start, [a lososd plugin](lososd-plugins.md#derisk-files) checks where
the installed Flatpak came from and who can change it, and then
`losos-derisk hold` whether it works here. The image's copy is used for
everything when:

- No Flatpak is installed, as on a first start without a network.
- The Flatpak is not from the LosOS remote, or that remote has another key than
  the image's.
- Somebody other than root can change its files.
- The image's copy is newer, going by `share/derisk/built` in both.
- The Flatpak's C library, which `/app/system/glibc` names, is older than the
  image's. The image's drivers and PAM modules could not load.
- `derisk help` from the Flatpak fails. It is tried once at each start, without
  any rights.
- This version failed on this PC before.

What goes wrong later counts too:

| What happens | What follows |
| --- | --- |
| A session, login screen or portal ends with an error in its first 20 seconds, or a login screen ends before it was shown | The image's copy starts in its place at once. That person gets it from then on. |
| A session crashes later | The person is back at the login screen, and their next session is the image's. |
| The display manager ends with an error | It starts again from the image's copy, on this PC and for everyone. |
| No login screen stays on the display for two minutes | The image's copy takes over on this PC, for everyone (`losos-login-health`). |

All of it is about one version. The next update of the Flatpak is tried again.

Root gets the image's copy in a terminal. Only derisk's own services start the
Flatpak's as root.

## Look and try

```sh
systemctl status losos-derisk                # which copy, and why
journalctl -b -u losos-derisk-files          # what the plugin found
cat /run/losos-derisk/version                # the Flatpak's version, if it is used
cat /var/lib/losos-derisk/failed             # versions that failed on this PC
cat ~/.local/state/losos-derisk/crashed      # versions that crashed for you
```

To go back to the image's copy until the next version, run `losos-derisk failed`
as root and sign out. Removing the version's line from the two files above has
it tried again.

`src/losos-derisk` is the program, `nixos/modules/derisk-from-flatpak.nix` has
its units, and the check `derisk-from-flatpak` tries each case in a VM.
