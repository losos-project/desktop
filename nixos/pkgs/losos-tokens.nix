# Relays the host's security keys and smart card readers into the machines
# (nixos/modules/tokens.nix, nixos/guest/tokens.nix, docs/tokens.md).
#
# Built from src/losos-tokens. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-tokens";
  version = "0.1.0";

  # The frames, CTAPHID's channels, uhid's layout and the readers' lease;
  # no devices needed. nixos/tests/tokens.nix relays a key and a reader.
  doCheck = true;

  meta = {
    description = "Lend the host's security keys and smart card readers to its machines";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-tokens";
  };
}
