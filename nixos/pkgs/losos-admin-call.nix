# Runs one of the OS's own commands as root for an administrator who has
# authenticated: the command people run and the service behind it
# (nixos/modules/admin-call.nix, docs/privileges.md).
#
# Built from src/losos-admin-call. The workspace's Cargo.lock pins every
# crate (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-admin-call";
  version = "0.1.0";

  # The request, who sent it, and the command's answer; polkit's part is
  # nixos/tests/admin-call.nix.
  doCheck = true;

  meta = {
    description = "Run one of the OS's own commands as root for an administrator who authenticated";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-admin-call";
  };
}
