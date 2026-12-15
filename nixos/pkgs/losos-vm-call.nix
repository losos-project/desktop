# Runs a command in one of the OS's service machines as if it ran on the
# host: the guest's server, the host's relay and the client a host command
# such as `nmcli` becomes (docs/network-machine.md, "Settings and nmcli").
#
# Built from src/losos-vm-call. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-vm-call";
  version = "0.1.0";

  # The wire format and who may call; the vsock half needs a machine.
  doCheck = true;

  meta = {
    description = "Run a command in one of the OS's service machines as if it ran on the host";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-vm-call";
  };
}
