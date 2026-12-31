# The container that the terminal's shells are in, and the way out of it for
# the system's own commands (nixos/modules/terminal-container.nix,
# docs/terminal-container.md).
#
# Built from src/losos-terminal. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  buildEnv,
  losos-workspace,
  getent,
  passt,
  systemd,
  util-linux,
  waypipe,
}:

let
  # Every program it runs, on the computer and in the container, which sees
  # the same store.
  tools = buildEnv {
    name = "losos-terminal-tools";
    pathsToLink = [ "/bin" ];
    paths = [
      getent
      passt
      systemd
      util-linux
      waypipe
    ];
    ignoreCollisions = true;
  };
in
losos-workspace.member {
  pname = "losos-terminal";
  version = "0.1.0";

  # What a command may be asked, the home folder and what comes into it. The
  # container itself is nixos/tests/terminal-container.nix.
  doCheck = true;

  passthru = { inherit tools; };

  meta = {
    description = "Open the terminal's shells in a container";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-terminal";
  };
}
