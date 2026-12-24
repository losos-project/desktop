# Keeps /home on every disk the system was installed onto
# (nixos/modules/home-disks.nix, docs/layout.md).
#
# Built from src/losos-home-disks. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-home-disks";
  version = "0.1.0";

  # The disks of a PC as a fake sysfs; no disk or root needed.
  doCheck = true;

  meta = {
    description = "Keep /home on every disk LosOS Desktop was installed onto";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-home-disks";
  };
}
