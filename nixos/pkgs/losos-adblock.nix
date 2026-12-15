# The system-wide ad blocker (docs/adblock.md): fetches EasyList-style
# filter lists, answers DNS for the domains they block in front of
# systemd-resolved, and compiles the rest into WebKit content blockers for
# Danube.
#
# Built from src/losos-adblock; the workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-adblock";
  version = "0.1.0";

  # The tests parse lists and DNS packets and compile from a temporary
  # directory: no network, no root.
  doCheck = true;

  meta = {
    description = "System-wide ad and tracker blocking from filter lists";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-adblock";
  };
}
