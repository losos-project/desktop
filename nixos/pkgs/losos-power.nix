# Saves power on battery and goes back to full speed on AC
# (nixos/modules/power.nix, docs/battery.md).
#
# Built from src/losos-power. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-power";
  version = "0.1.0";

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
