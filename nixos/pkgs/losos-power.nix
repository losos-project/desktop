# Saves power on battery and goes back to full speed on AC
# (nixos/modules/power.nix, docs/battery.md).
#
# Built from src/losos-power. Cargo.lock pins every crate with its SHA-256,
# and importCargoLock turns each pin into a fixed-output fetch.
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "losos-power";
  version = "0.1.0";

  src = ../../src/losos-power;

  cargoLock.lockFile = ../../src/losos-power/Cargo.lock;

  # What battery changes and ac puts back, and the voltage MSR's encoding,
  # on a fake /sys and /proc; no hardware or root needed.
  doCheck = true;

  meta = {
    description = "Save power on battery, undo it on AC";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-power";
  };
}
