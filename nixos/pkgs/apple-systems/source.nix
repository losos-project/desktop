# iDroid's source (github.com/tiann/iDroid, GPL-3.0-or-later), at the commit
# its release v0.13.0 was built from, with what LosOS changes in it: its kernel
# program runs in QEMU's user-mode emulation, on a PC that is not arm64
# (docs/apple-systems.md#how-it-runs-on-a-pc). The guest's own programs
# (guest.nix) are that release's.
{ applyPatches, fetchFromGitHub }:

applyPatches {
  name = "apple-systems-source";
  src = fetchFromGitHub {
    owner = "tiann";
    repo = "iDroid";
    rev = "4303b0f16d2c339d9c2df44ad9711fa0fa5d4673";
    hash = "sha256-h7F7GWEgJLZDIZbYRcfQMcmC3WNA8Lf3+iAjaL2uTTc=";
  };
  patches = [ ./run-in-qemu.patch ];
}
