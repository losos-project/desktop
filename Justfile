# Short names for the commands CI runs. Each recipe is one nix command; running
# nix directly does the same thing.
set shell := ["bash", "-euo", "pipefail", "-c"]

default:
  @just --list

# The disk image, or any other flake output (`just build installer`).
build target="image":
  nix build --impure -L ".#{{target}}"

# Evaluates both architectures, runs losos-security's tests, and on a builder
# with KVM boots the image in a VM.
check:
  nix flake check --impure -L

# rustfmt on every Rust crate.
fmt:
  cargo fmt --all

# Clippy on every Rust crate, or on the ones named: `just lint -p losos-netd`.
lint *args="--workspace":
  tools/losos-rules --clippy {{args}} --all-targets --locked

# Every code rule, the same ones LosOS has (AGENTS.md, Code rules).
check-code:
  bun nix/check-code.ts

# The Rust rules Clippy cannot check. Old findings may not grow; `just check-rules --update`
# after fixing some writes the lower counts down.
# With `--design` first, the design rules (docs/design-rules.md).
check-rules *args:
  tools/losos-rules {{args}}

# No source file over 200 lines; baselined ones may not grow. `just check-lines --update`
# after splitting one writes the new lengths down.
check-lines *args:
  bun nix/check-lines.ts {{args}}

# Boot the image in QEMU with UEFI firmware.
vm:
  nix run .#vm --impure
