# The LosOS Flatpak remote

Derisk, its core apps, and Danube are published as Flatpaks from the
same Nix builds the image ships (`nixos/pkgs/danube.nix`,
`nixos/pkgs/derisk.nix`, and derisk's own flake), on one remote anyone
can add:

```sh
flatpak remote-add --user --if-not-exists --prio=2 losos \
  oci+https://<proxy>/flatpak/
flatpak install --user losos org.derisk.files org.losos.Danube
```

`<proxy>` is the project's proxy (`proxy/`), which serves the remote at
`/flatpak/` out of two GHCR packages: `losos-project/losos-desktop/flatpak`
(the runtime and Danube, pushed by this repository's
`.github/workflows/flatpak.yml`) and `losos-project/derisk/flatpak`
(derisk and its core apps, pushed by derisk's own workflow). The proxy
builds the OCI index from the images' labels and serves their manifests
and blobs by digest, so an install never talks to GHCR directly. The
priority matters and is not decoration: see the runtime, below.

## The runtime: Flathub's, patched

Every app above runs on `org.freedesktop.Platform` — Flathub's runtime,
under its own ID and its own version (`//25.08`), mirrored from Flathub
by `tools/flatpak-runtime` and patched in two places:

- **LosOS's overlay rides in it.** QEMU, libvirt and their helpers
  (`nixos/pkgs/flatpak/runtime.nix`), so the apps that run machines
  (`org.derisk.machines`, the Android, Windows and macOS support apps,
  and derisk's session) have something to run them with once granted
  the device (next point).
- **The hardened allocator.** `libhardened_malloc.so` is preloaded by
  the runtime, and every app the exporter builds is linked against it
  (`nixos/pkgs/flatpak/export.nix`), because a sandbox may not set
  `LD_PRELOAD` for itself.
- **Nothing else.** The mirror is Flathub's tree and metadata apart
  from the overlay and the preload line, so an app built for Flathub's
  runtime runs on this one unchanged.

KVM by default is not the runtime's to grant — flatpak does not
inherit a runtime's permissions — so it is a global override:
`flatpak override --system --device=kvm` on LosOS Desktop (set by
`flatpak-losos.service`), `flatpak override --user --device=kvm`
anywhere else for one's own apps. Every app then has `/dev/kvm`
unless it overrides it back (`--nodevice=kvm` per app).

The ID staying Flathub's is the point. Flatpak installs a missing
runtime from the highest-priority remote that has it, and the LosOS
remote is added above Flathub (priority 2 to Flathub's 1; FlatPark is
0). So an app installed from Flathub, FlatPark or LosOS alike resolves
`org.freedesktop.Platform//25.08` to the patched copy here — every app
uses it, whatever its source. Adding the remote at the default priority
1 would tie with Flathub and resolve unpredictably, which is why the
command above names `--prio=2`.

## Signing

Each OCI bundle is GPG-signed by CI with the key in the `flatpak`
GitHub Environment of both repositories (only `main` may deploy to it).
The public key is `nixos/modules/losos-gpgkey.asc` in this tree,
fingerprint
`DC5FA028672A854EE6CEC513FEE76FB17C739C8E`
(LosOS Flatpak Signing). The image adds the remote with that copy
imported and verifies every install against it; locally, import it the
same way (`flatpak remote-add --gpg-import=…`) or verify the bundles'
signatures with `flatpak build-bundle`'s `--gpg-sign` counterpart out
of band. The private key never enters a Nix build: the exporter
produces unsigned commits, and signing happens in
`tools/flatpak-build`, beside nothing else.

## On LosOS Desktop: installed system-wide

An image built for the proxy adds the remote at boot
(`flatpak-losos.service`, priority 2, the tree's key imported) and
installs derisk and its core apps system-wide
(`flatpak-losos-install.service`, `--system`, so they are in
`/var/lib/flatpak` for everyone, kept current by
`flatpak update --system`). The image's own derisk stays the session's
— the Flatpak copies are a person's to update, reinstall or take to
another desktop, and are here before anyone asks. Set
`losos.flatpak.enable` and `losos.flatpak.remoteUrl` to change either
(`nixos/modules/flatpak-losos.nix`).

## What is published, and what is not

Published, from this tree: `org.losos.Danube`. From derisk's tree:
`org.derisk.Shell` (the session, nested in the host compositor as
`derisk session` runs anywhere), the core apps (`files`, `settings`,
`editor`, `viewer`, `calculator`, `monitor`, `store`, `machines`,
`android`, `windows`, `macos`, `ios`, `ipados`, `watchos`),
`org.derisk.terminal` and `org.derisk.agent`. The core apps are one binary,
`derisk-gpui`, behind a launcher each.

Not Flatpaks, on purpose: the image's daemons (`losos-machine`,
`losos-netd`, the machine programs), which are the system acting
through systemd, libvirt and devices; the installer and first-boot
setup, which need root and the disk; and derisk's portal backend,
which is the session's own. Those install with the image.

Three honest limits. The System Monitor Flatpak sees its sandbox's
processes, not the host's (a sandbox has its own pid namespace); the
image's monitor is the host's. Derisk-the-Flatpak runs nested and
without `--execute`'s systemd user units, which a sandbox has none of;
on LosOS the image's derisk is the session. And the Store Flatpak
installs through Flatpak's system helper where the host allows it;
elsewhere it installs for its user, as Flatpak itself decides.

## Building them yourself

In the common container image, or anywhere Nix is:

```sh
tools/flatpak-runtime --repo-only   # mirrored, patched runtime repo
tools/flatpak-build derisk-files    # one app, bundled signed if a key is set
DRY_RUN=1 tools/flatpak-build       # everything, pushed nowhere
```

A pull request runs the last of these in CI (`.github/workflows/flatpak.yml`
here and in derisk); a push to `main` signs and uploads.
