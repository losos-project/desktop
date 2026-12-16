# The persistent machines of a person's work: make a machine from a template,
# list, start, stop and remove them, through libvirt's own protocol.
#
# Built from src/losos-machine, in the workspace (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-machine";
  version = "0.1.0";

  # Names, images, the machine's definition and the command line, on fixtures:
  # no libvirtd, no KVM, no root.
  doCheck = true;

  meta = {
    description = "Makes, lists, starts, stops and removes the machines of a desktop";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-machine";
  };
}
