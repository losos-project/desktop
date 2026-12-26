# The operating-system half of the security report, on the system bus.
#
# Built from src/losos-security. The workspace's Cargo.lock pins every crate
# (workspace.nix), which vendors nothing else, so nix enforces the pins.
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-security";
  version = "0.1.0";

  # The suite is ten tests over a fixture tree: no TPM, no root, no network.
  # It is what distinguishes "the checks compile" from "the checks say the right
  # thing", so it runs on every build.
  doCheck = true;

  meta = {
    description = "Operating-system security checks served on the system bus";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-security";
  };
}
