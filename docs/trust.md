# What this trusts from outside

Everything the flake builds from, other than this repository, and how each
input is pinned.

- nixpkgs `nixos-unstable`: the channel tarball from `channels.nixos.org`,
  pinned by `narHash` in `flake.lock`. A different tarball fails the hash.
- Stock binaries from cache.nixos.org. The image uses nixpkgs' normal glibc
  package set with no libc-specific overrides, so Nix substitutes cached
  closures instead of rebuilding them.
- Upstream sources that nixpkgs fetches, each pinned by hash in nixpkgs, for
  packages built locally.
- Fixed-output inputs in the build closure. Nix takes the ones it needs from
  cache.nixos.org where that has them, checked against that cache's key, so a
  cold build doesn't depend on every upstream being up. They include source
  archives and can include pinned bootstrap tools or prebuilt upstream
  compilers. What the cache lacks comes from upstream and is checked against
  its derivation's hash.
- derisk: the `derisk` flake input from `github.com/losos-project/derisk`,
  pinned by revision in `flake.lock`, built by `nixos/pkgs/derisk.nix`, with
  its crates (mcsapi among them) pinned by its `Cargo.lock` and `cargoHash`.
  It is the desktop, the display manager and the portal backend. The `mcsapi`
  flake input is the same mcsapi commit and builds `x2mcsapi`.
- LosOS Connect: the `connect` flake input from
  `github.com/losos-project/connect`, pinned by revision in `flake.lock`. Its
  crates and its page's packages are pinned by its `Cargo.lock` and `bun.lock`,
  which have a hash for each.
- crates.io, for the dependencies of the programs under `src/`, which
  are one Cargo workspace pinned by the root `Cargo.lock` and checked by hash.
- Device firmware from nixpkgs' `linux-firmware`, pinned by hash. Vendors ship
  it prebuilt and nothing can compile it. `hardware.nix` ships it because
  amdgpu and nouveau can't start current GPUs without it.
- NVIDIA's driver: the production branch nixpkgs pins by hash, from
  `download.nvidia.com`. The userspace libraries and GSP firmware are NVIDIA
  binaries that its licence lets the image and binary cache redistribute
  unmodified. They are the image's only unfree package, added by
  `nixos/modules/nvidia.nix`, and load only with
  [a supported card](drivers.md). The open kernel module is built from
  NVIDIA's MIT/GPL source.
- ocrs' OCR models, `text-detection.onnx` and `text-recognition.onnx`, fetched
  by `nixos/pkgs/derisk.nix` from `ocrs-models.s3-accelerate.amazonaws.com` and
  pinned by hash. The URLs carry no version, so a changed file fails the hash.
  derisk reads every screenshot's text with them to black out secrets
  ([Screenshots](screenshots.md)). They are data that
  [rten](https://github.com/robertknight/rten) runs, with no code in them.
- Whisper's `base.en` speech model in 8 bits, `ggml-base.en-q8_0.bin`, fetched
  by `nixos/modules/enhanced-assistance.nix` from
  `huggingface.co/ggerganov/whisper.cpp` at a fixed commit and pinned by hash.
  [Enhanced Assistance](enhanced-assistance.md)'s Mic button uses it. It is
  data that whisper.cpp runs, with no code in it.
- The LosOS terminal client, `losos`, from `github.com/dasmatus/losos` at the
  commit in `nixos/pkgs/losos-pin.nix`: a sparse `fetchgit` of the directories
  it builds from, checked by hash, with its crates pinned by `Cargo.lock` and
  `cargoHash`. A second sparse fetch of the same commit, the box's modules and
  lososd's crates, is read only by `nix flake check` to boot a box in
  `nixos/tests/losos-box.nix`. The LosOS repository's release workflow proposes
  each new pin as a pull request ([LosOS boxes](losos-boxes.md)).
- Fedora's signed shim (`nixos/pkgs/shim-signed.nix`): shim and MokManager
  16.1 as Fedora's build system published them, pinned by hash and signed by
  Microsoft after shim-review. They stay prebuilt, because a rebuild would lose
  Microsoft's signature, and they are the first code a PC with
  [Secure Boot](secure-boot.md) runs from the ESP. shim also trusts Fedora's
  certificate, as any machine trusting Microsoft's third-party CA already does.
- PureDarwin, only for a person who picks it in
  [macOS app support](macos-apps.md#puredarwin). It is a prebuilt system
  image from PureDarwin's GitHub releases, at the version and checksum in
  `nixos/pkgs/puredarwin.nix`. It runs in a virtual machine of that person's
  own, and nothing of it is in the image. What
  [shows its apps here](macos-apps.md#its-apps-windows) is built from source.
- Ubuntu's and Fedora's images for virtual machines, only for a person who sets
  up [app support](linux-apps.md) for one: from `cloud-images.ubuntu.com` and
  `download.fedoraproject.org`, at the address and checksum in
  `src/linux-systems/src/image.rs`. Each runs in a virtual machine of that
  person's own, and nothing of either is in the image. What is installed in it
  comes from Ubuntu's and Fedora's servers and is checked by their own `apt`
  and `dnf`.
- dockur's container images, only for a person who sets up
  [Windows](windows-apps.md) or [macOS](macos-apps.md) app support:
  `dockur/windows` 6.05 and `dockur/macos` 3.12, prebuilt, from `ghcr.io`,
  each at the digest in `nixos/pkgs/container-images.nix`. Podman refuses
  anything else under that name. Their QEMU and scripts run in that person's
  own rootless container, which has the person's home for Windows and a folder
  of its own for macOS. A new version is a hand decision. What they download
  in turn, [Windows](windows-apps.md#where-windows-comes-from) and macOS, is
  not pinned here.
- iDroid's helpers for [Apple's systems](apple-systems.md), from its release's
  Android package at the version and checksum in
  `nixos/pkgs/apple-systems/guest.nix`: the installer of apps, the sound
  driver, the hooks and the graphics driver. They are free software, prebuilt
  because building them takes Apple's Xcode, and they run only inside a
  person's own iOS, iPadOS, tvOS, HomeView or macOS. `ikernel`, `fwprep` and
  `gpu-host` are built here from iDroid's and reims-vgpu's source. The systems
  themselves come from Apple, only for a person who sets one up, at the
  addresses in `src/apple-systems/src/firmware.rs`.
- Flathub, for apps installed later. Its repo file, with the signing key every
  install is checked against, is `nixos/modules/flathub.flatpakrepo` in this
  tree. The image adds the remote from that copy at boot and never fetches the
  key. Apps are Flathub's builds, sandboxed by Flatpak, and nothing in the
  image depends on them.
- The stores of apps for the guests ([the
  Store](store.md#apps-for-other-systems)), for what someone installs from them:
  F-Droid and IzzyOnDroid, whose lists are checked against the signing keys in
  `src/losos-catalogues`; winget's list from Microsoft and Homebrew's, each
  over HTTPS, with a SHA-256 for almost every installer; and Google Play and
  AppGallery when someone searches them. The apps run in the guests, never on
  the host.
- FlatPark, as an alternative Flatpak remote. Its repo file, with the signing
  key every install from it is checked against, is
  `nixos/modules/flatpark.flatpakrepo` in this tree. The image adds the remote
  from that copy at boot and never fetches the key. Flathub stays the primary
  remote. Apps are FlatPark's builds, sandboxed by Flatpak, and nothing in the
  image depends on them.
- [The LosOS Flatpak remote](flatpak-remote.md), an OCI remote on GHCR, with
  its list of images and their signatures on this site. The images are signed
  by a GPG key held in CI's `flatpak` GitHub Environment in both repositories.
  The public key every install is checked against is
  `nixos/modules/losos-gpgkey.asc` (fingerprint
  `DC5FA028672A854EE6CEC513FEE76FB17C739C8E`) in this tree, imported at boot
  and never fetched. The remote comes before Flathub, so whoever has that key
  can replace the runtime of every app. The runtimes are Flathub's builds, with
  Flathub's signature checked in CI, and the additions named there. They can
  replace derisk as well, whose session, lock screen, login screen and display
  manager LosOS starts from it [without a sandbox](derisk-from-flatpak.md), so
  the key gives what the image's key gives: root.
- [The LosOS app](losos-boxes.md#the-losos-app), from the LosOS project's own
  Flatpak remote at `losos.dasmat.us`. Its repo file, with the signing key
  every install is checked against (fingerprint
  `8057C302FB7CF467BFF1FD25C60873022BA6D513`), is
  `nixos/modules/losos-app.flatpakrepo` in this tree and never fetched. The
  app is installed by itself, so whoever has that key can put a program in
  every user's app grid, in Flatpak's sandbox. The remote cannot replace a
  runtime or any other app of the system.
- The project's [binary cache](binary-cache.md) in GHCR, through `proxy/`. It
  holds optional paths that CI stores and signs. Clients check every narinfo
  against the public key they trust, so the proxy and GHCR carry bytes but
  can't vouch for them.
- In CI only, the container its jobs run in, `ghcr.io/losos-project/common`,
  which [losos-project/common](https://github.com/losos-project/common/tree/main/ci)
  builds with Nix from its pinned nixpkgs. `ci.yml` names it by digest. Nix is
  needed to build Nix, so the Nix in it is the one bootstrap. After it, `.#nix`
  is nixpkgs' Nix package for a build host.

## The component inputs

derisk, mcsapi and connect are flake inputs (`flake.nix`). `nixos/pkgs/sources.nix`
fetches each at the revision `flake.lock` pins with `builtins.fetchGit`, and
the inputs are `shallow=1`, so Nix takes that one commit and not the history. The
revision and `narHash` are the pin: a fetch that yields a different tree fails,
and `nix flake metadata` shows exactly what the image builds. A clone needs no
flags, because the sources are fetched at evaluation.

To move one:

1. Run `tools/nix-refresh-hashes --list > before.txt`.
2. Run `tools/update-lockfiles`, or by hand
   `nix flake lock --override-input <name> git+https://github.com/losos-project/<name>?rev=<rev>&shallow=1`.
3. Run `tools/nix-refresh-hashes before.txt`, which rewrites the `cargoHash` in
   `nixos/pkgs/*.nix` if the component's `Cargo.lock` changed. There is no
   source hash to update, because the locked commit names the tree.

derisk's `Cargo.lock` still fetches mcsapi by git revision, so keep the
`mcsapi` input at the revision that lock names, and the `rev` of the mcsapi
crates in `src/danube/crates/danube-window/Cargo.toml` with it. The Monday lockfile update
moves all three to releases ([Keeping the pins current](#keeping-the-pins-current)),
and a manual move in between stays.

The sources come from the lock, not through the overlay, because the overlay is
imported standalone by the OS's module set (`nixos/modules/base.nix`) and by
every VM test (`nixos/tests/*.nix`). Threading three arguments through all of
those would only produce the store path the lock already names.

## Keeping the pins current

Every Monday the `lockfiles` workflow (`.github/workflows/lockfiles.yml`) runs
`tools/update-lockfiles`, which you can also run by hand. It:

- Runs `nix flake update` on nixpkgs, Home Manager and `connect`, which has no
  releases to follow, by name, so the other component inputs don't move a second
  way.
- Runs `cargo update` on every `Cargo.lock` and resolves `bun.lock` again,
  within their manifests, using cargo and Bun from the new nixpkgs. Bun takes no
  release younger than three days (`bunfig.toml`). Danube's `Cargo.toml`
  names mcsapi by revision, which first moves to the `mcsapi` input's.
- Moves the component inputs to releases. derisk and mcsapi publish GitHub
  releases on the OS's cadences ([Release cadences](releases.md#release-cadences))
  and cut weekly ones at 02:17 UTC, before this runs. `derisk` moves to
  its newest weekly release, and `mcsapi` to the revision derisk's
  `Cargo.lock` names at that release. Pins only move forward, so one moved past
  the release by hand stays until a newer release passes it.
- Runs `tools/update-packages` to move the custom packages' upstream pins,
  forward only, with the hash each upstream lists, so an unreachable fetch
  never leaves a stale hash. Those are the Android emulator, to Google's stable
  channel, downloaded once to hash and checked against Google's SHA-1, and
  the container of `ci.yml`, to the digest GHCR has for its newest build. It
  also moves [glibc's fixes](building.md#glibc-fixes-before-nixpkgs) to the ones
  in nixpkgs' `staging` branch.

  The emulator's system image, shim-signed's Fedora build and reims' commit
  stay hand decisions. The losos client's pin belongs to the losos
  repository's desktop-pin workflow.
- Runs `tools/refresh-linux-image` to move the Ubuntu image that the games
  machine (`losos-gaming create --linux`) and [Ubuntu app
  support](linux-apps.md) download to Canonical's newest dated release, and
  Fedora app support's to Fedora's newest version, each with the hash that the
  release itself lists. Both drop old releases, so those pins go stale with no
  lockfile moving at all. Machines that are set up already stay as they are.
- Runs `tools/nix-refresh-hashes` to re-fetch every fixed output pinned here
  whose derivation changed, and write back its real hash. It must re-fetch,
  because a stale hash still names the old store path, and a machine or cache
  with the old output would build with it unnoticed. The hash of
  losos-docs' packages moves this way when `bun.lock` does.

A hand-made bump goes stale the same way before it merges: a component input
moved in `flake.lock`, a `Cargo.lock` or `bun.lock`, or a package in
`nixos/pkgs`. The `hashes-pr` workflow (`.github/workflows/hashes-pr.yml`) runs
`tools/nix-refresh-hashes` on such a pull request, against the revision the
branch left main at, and adds one plain commit with the right hashes to the
branch (`fix: refresh the pinned hashes this branch left stale`). It never
force-pushes: if the branch moved meanwhile it pushes nothing, and the push that
moved it runs the workflow again. Pull before your next push, since the branch
is one commit ahead of your copy. It needs `LOCKFILE_UPDATE_TOKEN` to push, so
that the new commit gets CI, and it skips drafts (they refresh when marked
ready) and forks. Without the token a stale hash fails the check and the log
holds the diff to apply.

The result is one pull request, `chore(deps): update lockfiles`, on the
`lockfiles/update` branch, set to merge when its checks pass. It gets the same
CI as any pull request, so a lockfile that breaks the build fails there. The
squash merge lands on main, and a green `ci` publishes that night's release.

> [!IMPORTANT]
> The workflow needs `LOCKFILE_UPDATE_TOKEN`, a fine-grained token with
> Contents and Pull requests write. Main's rules refuse direct pushes and wait
> for the pull request's checks before a merge. A branch or merge pushed with
> Actions' own token starts no workflow, so without this token the checks never
> run and the merge never goes through.

android_translation_layer stays a `fetchgit` pin. It is an upstream fork, off
by default, and its tree is close to half a gigabyte, which the flake would
otherwise copy on every evaluation. The LosOS client is a sparse `fetchgit`
pin too, because the client needs 3 MB of a much larger repository.
