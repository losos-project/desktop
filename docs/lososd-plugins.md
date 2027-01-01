# lososd plugins

A lososd plugin is a WebAssembly program that does one job for the system and
can reach nothing but what its manifest lists. LosOS's server daemon, lososd,
is made of them. The code that runs them is shared
([losos-project/common](https://github.com/losos-project/common),
`crates/plugin-host`), and LosOS Desktop uses it for work that root has to do
and that reads files somebody may have tampered with.

Desktop has no lososd that stays. A unit starts `losos-plugin-run`, which loads
the plugins of one folder, runs each one's start job and ends. Like lososd, it
loads only files below `/nix/store` that root owns, that nobody may write to,
and that are on a read-only file system. On an installed system that is the
signed image.

On Desktop the plugins are interpreted and not turned into machine code, which
[no service may make](jit.md) while it runs.

## derisk-files

derisk starts from [its Flatpak](derisk-from-flatpak.md), its display manager and
the setup included, which run as root. The image keeps its own copy for when
there is no Flatpak, or none that may be used.

Whoever can change a program that root runs is root. `derisk-files` therefore
looks at the installed `org.derisk.Shell` at every start, before anything of
derisk runs, and takes it only if all of this is true:

| What | Why |
| --- | --- |
| The remote `losos` has exactly one key, the image's, and its signatures are checked | Flatpak checks an image's signature with that key, when it downloads it |
| This version was installed from that remote | An app of the same name from another remote has another key, or none |
| The folders from `/var/lib/flatpak` down to its files are root's, and nobody else may write to them | Otherwise a program without root's rights could replace them |
| It is not older than the image's copy | An old version can have holes that are fixed in the image |

Then `/run/losos-derisk/files` has one line, the path of the Flatpak's files. If
anything is wrong there is no such file, and derisk starts from the image. The
journal says why:

```sh
journalctl -b -u losos-derisk-files
```

What the check cannot do is verify the files themselves: Flatpak keeps no
signature for them once they are installed. Somebody who already was root can
have changed them. The files of the image are checked each time they are read,
so this is one thing that the image's copy has and the Flatpak does not.

The manifest lets the plugin read `/var/lib/flatpak`, the image's key and the
date of the image's derisk, and write to `/run/losos-derisk`. It has no network
and starts no programs. `nixos/modules/derisk-files.nix` has the unit and the
manifest.

## Writing one

A plugin is a crate in `plugins/`, listed in the `Cargo.toml` at the root, that
implements `losos_plugin::Plugin`. `plugins/derisk-files` is an example:

- The crate is a `cdylib` for the plugin and an `rlib` for its tests, which run
  on your computer without the host: `cargo test -p derisk-files`.
- What it asks the host for is behind a trait, here `Machine`, so that the tests
  can have a computer of their own.
- `nix build .#lososd-plugins` builds all of them as WebAssembly components.
- Its manifest is made by its module, because the paths in it are the system's.
  It names the folders, programs and addresses the plugin may use. The host
  refuses everything else, and stops a plugin that runs too long.
