//! An install of LosOS's layout (`losos.storage.stateless`), offline, as
//! LosOS's `losos-ctl install` does it, through losos-project/common's
//! installer core (`losos-install-core`).
//!
//! The image path (repart, then sysupdate) is the rest of this crate and
//! stays as it is; this one runs only when the medium carries
//! [`medium::MANIFEST`], which installer.nix writes when the OS it was built
//! from has the switch on. Then an install:
//!
//! 1. writes `/etc/keys/persist-keyfile` on the live system, 4096 hex
//!    characters (common's `Keyfile`, never raw bytes);
//! 2. copies the flake the medium carries and writes `install-target.nix`
//!    into it: the drives by a stable path, the firmware, the unlock and the
//!    architecture ([`target`]);
//! 3. points the prebuilt disko script's fixed drive names at the drives
//!    picked and runs it ([`plan::Extra`]);
//! 4. seals a TPM2 token with `--tpm2-pcrs=`, where there is a chip;
//! 5. installs the closure the medium carries for this firmware and unlock
//!    with `nixos-install --system`, from the medium's own store, offline;
//! 6. lays the flake at `/persist/etc/nixos` as a git repository, the one
//!    the installed system rebuilds from (rebuild.nix), with its
//!    install-target.nix inside.
pub mod medium;
pub mod plan;
pub mod runner;
pub mod serve;
pub mod stages;
pub mod target;
