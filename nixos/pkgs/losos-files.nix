# `losos-files`: the files machine's drives for Files and a terminal, and
# the half of root's that hands it the PC's own (docs/files-machine.md).
#
# Built from src/losos-files. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-files";
  version = "0.1.0";

  # Which drives are offered, and what libvirt is told of one.
  doCheck = true;

  meta = {
    description = "Open and eject the drives in the files machine";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-files";
  };
}
