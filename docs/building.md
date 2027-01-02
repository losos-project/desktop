# Building

Pass `--impure` whenever you build an image, installer, QCOW2, release, UKI or
VM. The flake reads environment variables to decide where the image updates
from. With none set, it updates from the channel's newest GitHub release
([Updating from GitHub Releases](releases.md#updating-from-github-releases)).
Set `LOSOS_PROXY_URL` to a deployment of `proxy/` ([Binary cache](binary-cache.md))
and the image updates from, and pings, that deployment instead.
`LOSOS_PING_URL` names an address for the [pings](pings.md) alone.

```sh
nix build --impure              # the disk image: dd it to a disk and boot
nix build .#installer --impure  # the installer ISO, which installs the channel's
                               # newest release, not this build
nix build .#release --impure    # the files CI publishes
nix run .#vm --impure           # boot the image in QEMU with UEFI firmware
nix flake check        # the configuration, the losos-security and
                       # losos-installer tests, and a VM boot test on a KVM builder
```

Nix takes the stock nixpkgs closure from cache.nixos.org and builds the image
and the project's own packages locally, unless the project's
[binary cache](binary-cache.md) has them. `systemd-repart` builds the image
inside the sandbox, with no loop device, root or KVM. Only the VM tests need KVM.

> [!IMPORTANT]
> The build user must be able to create user namespaces, because
> `systemd-repart` runs under `unshare --map-root-user`. Ubuntu 23.10 and later
> block them for unprivileged processes through AppArmor, and the image build
> fails. Run `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`,
> as CI does, or set it in a file under `/etc/sysctl.d/` to keep it.

> [!WARNING]
> Two VM tests hold a release back in CI: `start` and `start-bios`, which start
> the image twice under UEFI and on a legacy BIOS and wait for the login screen.
> Every other VM test's failure is only a warning in the run summary. A job turns
> red when a test in it was never tried, such as when its disk filled up, but that
> does not hold a release back. Run `nix flake check` locally to see a real
> failure.

## Dependencies are fetched shallow

A clone of Zed, which GPUI comes from, is most of a gigabyte, so nothing here
fetches a dependency's history:

- The `derisk` and `mcsapi` inputs in `flake.nix` are `shallow=1`, and
  `nixos/pkgs/sources.nix` fetches them shallow too, so both resolve to the
  same store path.
- Danube's vendored crates (`nixos/pkgs/danube-source.nix`) take Zed
  through `outputHashes`, which makes nixpkgs fetch the one pinned commit with
  depth 1. A new Zed revision in `Cargo.lock` needs the new hash,
  which the build prints when it fails.
- `.cargo/config.toml` asks a nightly Cargo to fetch git
  dependencies with depth 1. A stable Cargo ignores it and clones in full.
  derisk and mcsapi carry the same file, and take Zed in Nix through the same
  kind of hash in `nix/crane.nix`.

## Check a change to `nixos/`

Evaluate the image. This runs every module and assertion without building it:

```sh
nix eval --raw .#nixosConfigurations.losos-desktop-x86_64.config.system.build.toplevel.drvPath
```

The Rust rules are `cargo-losos-rules` from
[losos-project/common](https://github.com/losos-project/common/tree/main/crates/cargo-losos-rules),
the same ones LosOS has. `just check-rules` holds the ones Clippy cannot check:
private fields, methods instead of free functions, enums instead of constants,
short doc comments, tests in their own files, and no new unsafe code. The
findings that were here before are counted in
`nix/cargo-rules.json` and `nix/rule-debt/`; a count may fall and not rise, and
`just check-rules --update` writes the lower ones down.

`just check-rules --design` (part of the `code-rules` flake check) holds the
[design rules](design-rules.md): no gray text, no fixed colours, and no address,
path or name written into the code.

Only a small crate that does nothing but call one C library or system
interface may hold unsafe code. It names what it calls as `unsafe` under
`[package.metadata.losos]` in its `Cargo.toml`, and leaves out
`[lints] workspace = true`; `src/losos-login-pam` is an example.

`just lint` is Clippy with that tool's lints, and CI runs it over the whole
workspace. Plain `cargo clippy` does not know them. Danube's crates need WPE
WebKit's headers for it; on a system without them, name the crates you changed
with `-p`. A newer Clippy can find more, so CI uses the version in
`.github/workflows/clippy.yml`.

No source file may pass 200 lines, so a person can still read the code without
help. `just check-lines` fails a new file over the limit and any file in
`nix/line-limit.json` that grows. After splitting one of those files by purpose,
`just check-lines --update` writes the shorter lengths down.

`just check-code` runs these together with the rules for TypeScript, for the
text of every file, and for what may be in the repository (lock files,
dependencies, no film or archive). It is the `code-rules` flake check and
workflow. The workflow also compares the lists of old findings with main's, so
they only get shorter. Another workflow, `pr-rules`, checks the title and
description of each pull request. The checks are LosOS's, and `AGENTS.md` lists
every rule.

`just` has short names for these commands.

## CI's container

CI's Linux jobs run in LosOS's CI image, `ghcr.io/losos-project/common`, the one
that derisk, mcsapi and LosOS use. To repeat a job's steps, start it in a
checkout:

```sh
docker run --rm -it --privileged -v "$PWD:/work" -w /work ghcr.io/losos-project/common
```

The image has Nix, git, curl and little else, and these scripts give a job the
rest. They work in that image only.

| Script | What it does |
| --- | --- |
| `tools/ci-setup` | adds the programs you name, and with `--nix` turns on Nix's sandbox, KVM and the project's [Nix cache](binary-cache.md) |
| `tools/ci-session` | runs a command as a person signed in to a PC, with a systemd user manager |
| `tools/ci-card` | gives the container a stand-in for a graphics card |

These jobs run somewhere else:

- `clippy.yml` runs in Arch Linux, because it compiles Danube against the
  WebKit that Danube's machine has, which is Arch's.
- The macOS and Windows jobs of `app-windows.yml` need those systems.

## The Rust programs

Every Rust crate in the repository is a member of one Cargo workspace: the
`Cargo.toml` and `Cargo.lock` at the root. `cargo build -p losos-netd` works
from the root as in any workspace. `danube` and `danube-gpc` compile only where
WPE WebKit's headers are installed, so elsewhere leave them out: `cargo test
--workspace --exclude danube --exclude danube-gpc`. `danube-sandbox` links
libseccomp.

Cargo fetches the git dependencies of every member before it builds any one of
them. The first cargo command in a new checkout therefore clones Zed too, about
two minutes and 1.6 GB in all.

Nix builds the workspace in parts.
[`nixos/pkgs/workspace-part.nix`](https://github.com/losos-project/desktop/blob/main/nixos/pkgs/workspace-part.nix)
cuts out some members with the packages of `Cargo.lock` that they reach:

- [`nixos/pkgs/workspace.nix`](https://github.com/losos-project/desktop/blob/main/nixos/pkgs/workspace.nix)
  takes the programs under `src/` and builds them with crane: the dependencies
  first, then each program on top of them, so `nix build .#losos-netd` does not
  compile tokio again. The dependencies are compiled with `-p` for one program
  after another, because Cargo picks their features from the packages it is
  given; a build of the whole part at once would match none of them. Each
  program's source is its own crate and the members it names with `path`
  ([`workspace-source.nix`](https://github.com/losos-project/desktop/blob/main/nixos/pkgs/workspace-source.nix));
  the other members are there as manifests with empty targets. A change to one
  program therefore rebuilds it and what uses it, and no other program. A new
  program goes into `members` and gets a recipe that calls
  `losos-workspace.member`. The Windows-only programs (the Windows installer,
  `windows-app-server`) are built from the same part by nixpkgs'
  cross-compiling `buildRustPackage`.
- `nixos/pkgs/lososd-plugins.nix` takes [the plugins](lososd-plugins.md) in
  `plugins/` and builds them as WebAssembly.
- `nixos/pkgs/danube-source.nix` takes Danube's crates, which its machine
  compiles from the CD ([Danube](danube.md)) with `--profile danube`.

`proxy/` is WebAssembly and not part of the image. `proxy/build.sh` builds it
alone, with `[profile.proxy]`, and fetches nothing.

## glibc and stock packages

`nixos/desktop.nix` selects nixpkgs' standard `x86_64-linux` platform, and the NixOS configuration uses nixpkgs' stock glibc packages. The
only overlay adds this repository's own packages. GTK, Qt and the rest of
nixpkgs keep nixpkgs' defaults, so they substitute from cache.nixos.org. glibc's
NSS lets account lookups see systemd-homed users through `nss-systemd` and the
nscd forwarder.

Everything the overlay builds links with [mold](https://github.com/rui314/mold)
instead of `ld.bfd`: derisk, `losos-installer`,
`losos-security`, `losos-swap`, `losos-home-disks`, `losos-adblock`, the LosOS client `losos`,
`x2mcsapi` and libhybris. The overlay builds them through one helper,
`callWithMold`, which gives a package nixpkgs' stdenv and a `rustPlatform`
built on it, both through `stdenvAdapters.useMoldLinker`, so the C compiler and
the `cc` that rustc links with both pass `-fuse-ld=mold`. A new package gets
mold by being called through the helper, with no list to maintain. Each of
these builds runs one Cargo job, to keep memory down. derisk's run four
(`callWithJobs 4`) and need up to 4 GB each, so on a computer with little
memory build with `--max-jobs 1`, as CI does.

derisk is seven programs, each a build of its own. The crates they are made of
are compiled once, by `derisk.dependencies`
(`nixos/pkgs/derisk/dependencies.nix`), and every program starts from them.
That build is repeated when derisk's `Cargo.lock` or one of its manifests
changes, and not for a change to its code alone. What each program asks Cargo
for is in `nixos/pkgs/derisk/programs.nix`, which both read: a flag added in
one place alone would have the program compile those crates again.

Packages taken unchanged from nixpkgs keep its linker, because a different
stdenv would stop them substituting from cache.nixos.org.

## glibc fixes before nixpkgs

A new glibc in nixpkgs rebuilds every package, so a fix waits weeks in nixpkgs'
`staging` branch before `nixos-unstable` has it. LosOS does not wait:

- `nixos/pkgs/glibc-fixed.nix` builds glibc with the patch from `staging`. That
  is the only package built for it.
- `nixos/modules/glibc-fixes.nix` puts the result into the image in place of
  nixpkgs' glibc, under the same store paths. Every other package stays as it is
  in cache.nixos.org and runs on the fixed glibc. The store path still names the
  old patch level, such as `glibc-2.44-94`.
- The build fails when the fixed glibc has other files than the one it replaces,
  or needs a store path that one did not.
- Once the channel has the same patch level or a newer one, nothing is replaced.

The machines that run from the computer's store have the fixed glibc too, and so
do the machine templates. [derisk's Flatpaks](flatpak-remote.md#derisk) bring a
glibc of their own, and so do QEMU and its helpers in the hardened runtimes. They
take the same one when they are built: derisk's repository has a copy of
`glibc-fixed.nix` and `tools/update-glibc`. Not covered are the initrd, the
installer ISO, and the glibc that Flathub's runtimes come with.

`tools/update-glibc` moves the patch to the newest one in `staging`. It runs
every Monday with [the other pins](trust.md#keeping-the-pins-current). When a
flaw cannot wait until then, run it by hand and open a pull request.

nixpkgs has an option for the same purpose, `system.replaceDependencies`. It
copies every package that uses glibc, and it has to build the whole system
before Nix can evaluate it, which `nix flake check` would do for each test.

## glibc or musl

The OS uses glibc. It was built on musl until 1 October 2026. Most of it would
work without glibc: in January 2027 systemd, an encrypted account and derisk ran
on musl. The reasons to stay:

- cache.nixos.org has almost no packages built on musl, so CI would build nearly
  everything for each update. A security fix would take longer to arrive.
- NVIDIA makes its driver's libraries for glibc only.
- systemd calls its musl support incomplete, and lists systemd-homed among what
  does not work with it. It needs a service that answers account lookups.

The program that starts everything with more rights than its user, NixOS's
setuid wrapper, is built on musl already. Look at musl again when everything
that uses an NVIDIA card runs in a runtime with its own glibc, and CI can build
the whole OS in a day.

## Building on a host running systemd-oomd

The heavy derivations, such as derisk, image assembly and
the VM test guests, need more memory than a desktop keeps free. On a multi-user
Nix install they all run inside `nix-daemon.service` in `system.slice`. Desktop
distributions often have systemd-oomd watch `system.slice` (Fedora kills at 80%
memory pressure). When the build crosses that line, oomd kills the worst cgroup
in the slice. That is `nix-daemon.service`, which takes every running build
with it, or an unrelated service next to it.

Give oomd the build itself as its target:

```ini
# /etc/systemd/system/nix-daemon.service.d/oomd.conf
[Service]
# Above this the kernel reclaims memory from the builders, not the desktop.
# MemoryHigh takes no percentage: leave the host half the RAM (10G of 16 GB).
MemoryHigh=10G
# A lower line than the slice's, so oomd kills the build, not the machine.
ManagedOOMMemoryPressure=kill
ManagedOOMMemoryPressureLimit=50%
```

Run `systemctl daemon-reload`. The setting applies at the daemon's next start.
To see what your host watches today, run
`systemctl show system.slice -p ManagedOOMMemoryPressure -p ManagedOOMMemoryPressureLimit`.

On a NixOS host, set the same keys in
`systemd.services.nix-daemon.serviceConfig`. On a single-user install, where
builds run in your session, wrap the build:

```sh
systemd-run --user --scope -p ManagedOOMMemoryPressure=kill \
	-p ManagedOOMMemoryPressureLimit=50% -- nix build …
```

CI builds one derivation at a time (`--max-jobs 1`) for the same reason:
parallel builds filled a 16 GB runner until it stopped responding.
