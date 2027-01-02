# What this is?

A based NixOS config made as an appliance aimed to be very secure.

# Where are the files?

```bash
tree .
```

or

```bash
find .
```

whichever is better. `flake.nix` and the modules in `nixos/` are the OS,
`src/` holds this repository's own programs, `docs/` says how each piece is
built, and `website/` turns `docs/` into the documentation site.

# Where can I learn about the OS?

The docs are in `docs/`, starting at `docs/index.md`. Building is in
`docs/building.md` and the comment at the top of `flake.nix`.

# How can I start working?

Make sure you have installed Nix with flakes enabled. Run `nix develop` for
the dev shell (or let direnv load it: `.envrc` is `use flake`). Then:

```bash
nix build --impure      # the disk image (just build)
nix flake check         # the configuration, the tests, and with KVM the VM boot tests (just check)
nix run .#vm --impure   # boot the image in QEMU with UEFI firmware (just vm)
cargo fmt --all         # format the Rust crates (just fmt)
```

`docs/building.md` has the rest, including why `--impure` is needed.

Please also read the PR template at `.github/pull_request_template.md` to learn more.

[CONTRIBUTING.md](CONTRIBUTING.md) is one line on purpose: read the docs
and/or ask your agent about this codebase before deciding to do anything.

I've automated (with the help of agents) the most annoying parts.

We use Conventional Commits in order for changes to be easily findable and sortable.

Derisk's compositor is Wayland-only. `xwayland-satellite` is Xwayland, an X
server for running X11 apps that runs as a Wayland client. Do not add NVIDIA's
`egl-x11` on the assumption that derisk uses XWayland.

Derisk's compositor draws on the CPU and the GPU and shares the work by the time each
takes; text and widgets are always the CPU's (`docs/rendering.md`). Where the GPU
cannot draw, the CPU draws all of it.

# Code rules

These are LosOS's (dasmatus/losos), and CI holds every one of them: the
`code-rules` workflow and flake check run `bun nix/check-code.ts`
(`just check-code`), and the `pr-rules` workflow reads each pull request.

1. No file over 200 lines, no function over 100. `nix/check-lines.ts` fails on
   a new long file and on any file in `nix/line-limit.json` that grows. Split
   by purpose, one job per file with a name that says it, then run
   `bun nix/check-lines.ts --update`.
2. Clippy's `all`, `pedantic`, `perf` and `too_many_lines` are denied through
   `cargo losos-rules --clippy`, never silenced by an `allow` or `expect`
   attribute.
3. `cargo losos-rules` holds the rest for Rust: every function a method
   (`main` and test code aside), no `const` or `static` (an enum instead), doc
   comments of five lines at most, no one-letter names, no `pub` fields, tests
   in their own files (a source file only declares `#[cfg(test)] mod tests;`),
   `[lints] workspace = true` in every member, and `#![no_std]` with `alloc`
   unless the crate's `[package.metadata.losos]` says why not. Only a crate
   that does nothing but call one C library may hold `unsafe` code, and names
   it there.
4. `nix/check-rules.ts` holds TypeScript to the same: short doc comments, enums
   instead of SCREAMING_CASE constants, no open fields of a class, tests in
   test files, and nothing from `node:` that Bun has itself. In every text file
   it refuses em dashes, links to an agent's session, and comments that silence
   a linter.
5. `nix/check-tree.ts`: no film, sound, office document, archive or disk image
   in the repository; one `Cargo.lock` and one `bun.lock`; no linter but Bun's
   and Cargo's; and a new dependency only with its reason under `why` in
   `nix/tree-rules.json`. A crate lists another one of the workspace only when
   its code uses it, and Cargo denies what no member takes from
   `[workspace.dependencies]`.
6. What was there before is listed in `nix/line-limit.json`,
   `nix/code-rules.json`, `nix/tree-rules.json`, `nix/cargo-rules.json` and
   `nix/rule-debt/`. Never add to a list or raise a number by hand:
   `nix/check-baselines.ts` compares each with main's. After a cleanup,
   `--update` writes the lower numbers down.
7. Conventional Commits. No `Co-Authored-By`, `Generated with` or session links
   in commits, pull requests or branch names.
8. A pull request follows `.github/pull_request_template.md`, every section
   filled, with a picture before and after of anything a person can see, or
   "No visible change." and why. Say what did not run. An attribution block,
   when one is required, is the first two lines. Try a draft with
   `bun .github/scripts/pr-rules.ts --file BODY.md "TITLE"`.
9. No gray text, fixed colours, tick boxes or hardcoded addresses, paths and
   names: `docs/design-rules.md` has the rules, and
   `just check-rules --design` checks them.

# Unfinished work

`docs/not-done.md` is the checklist of what is missing, for this repository and
for derisk, mcsapi, common and connect. Some pages of `docs/` keep a shorter one
of their own.

1. A pull request that finishes a point ticks its box (`- [x]`) in the same
   change, in every list that has it, and corrects the words after it. The point
   stays on the page.
2. Tick only what a test, a CI run or an installed system has shown to work, and
   say in the pull request which one. Code that nobody has run stays open.
3. A point that is done in part becomes two: one ticked, one open.
4. A pull request that leaves something undone adds an open box for it.
5. When the work is in another repository, the pull request here that takes it
   in, such as the new pin in `flake.lock`, ticks the box.

# Before pushing

Run `just lint`, `just check-code` and `nix flake check` before pushing. CI
runs the same checks, and they are not to be skipped.

Do not put anything under this line.
