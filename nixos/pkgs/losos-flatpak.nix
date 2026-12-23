# `flatpak` for the host's terminal, which runs the Flatpak machine's
# (docs/hypervisor.md, "In a terminal").
#
# Built from src/losos-flatpak, in the workspace (workspace.nix). Its half in
# the machine is linked statically: the host writes it into the machine, which
# has none of the store paths a dynamic one would load.
{
  lib,
  stdenv,
  glibc,
  losos-workspace,
}:

let
  target = stdenv.hostPlatform.rust.rustcTarget;

  guest = losos-workspace.member {
    pname = "losos-flatpak-guest";
    version = "0.1.0";
    cargoExtraArgs = "--locked -p losos-flatpak --bin losos-flatpak-guest";
    # The workspace's dependencies are built to be linked dynamically.
    cargoArtifacts = null;
    env = {
      # Named, so that the flags are the program's alone: a build script that
      # finds the static libc does not run.
      CARGO_BUILD_TARGET = target;
      CARGO_BUILD_JOBS = "1";
      RUSTFLAGS = "-C target-feature=+crt-static -L native=${glibc.static}/lib";
    };
    # Tested with the host's half, below.
    doCheck = false;
  };
in
losos-workspace.member {
  pname = "losos-flatpak";
  version = "0.1.0";

  # The frames, the files that go along, and both kinds of run over a socket;
  # the machine itself is nixos/tests/flatpak-command.nix's.
  doCheck = true;

  postInstall = ''
    rm $out/bin/losos-flatpak-guest
    install -Dm755 -t $out/libexec ${guest}/bin/losos-flatpak-guest
  '';

  meta = {
    description = "Runs the Flatpak machine's flatpak from the host's terminal";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "flatpak";
  };
}
