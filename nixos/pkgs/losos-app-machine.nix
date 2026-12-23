# Each Flatpak app in a libkrun machine of its own (docs/app-machines.md):
# `losos-app-machine`, and the `flatpak` that opens apps through it.
#
# Built from src/losos-app-machine. The workspace's Cargo.lock pins every
# crate (workspace.nix).
{
  lib,
  callPackage,
  buildEnv,
  makeWrapper,
  losos-workspace,
  bubblewrap,
  flatpak,
  podman,
  util-linux,
  waypipe,
  xdg-dbus-proxy,
  xwayland-satellite,
}:

let
  # Every program it runs, on the host and in the machine, which sees the
  # same store.
  tools = buildEnv {
    name = "losos-app-machine-tools";
    pathsToLink = [ "/bin" ];
    paths = [
      (callPackage ./crun-app-machines.nix { })
      bubblewrap
      flatpak
      podman
      util-linux
      waypipe
      xdg-dbus-proxy
      xwayland-satellite
    ];
  };
in
losos-workspace.member {
  pname = "losos-app-machine";
  version = "0.1.0";

  # What it reads and what it lets through; a machine takes KVM, which
  # tools/app-machine-test has.
  doCheck = true;

  nativeBuildInputs = [ makeWrapper ];
  postInstall = ''
    wrapProgram $out/bin/losos-app-machine --set LOSOS_APP_MACHINE_TOOLS ${tools}/bin
    mkdir -p $flatpak/bin
    makeWrapper $out/bin/losos-app-machine $flatpak/bin/flatpak --add-flags flatpak
  '';
  # Apart, for the computers whose `flatpak` it is to be.
  outputs = [
    "out"
    "flatpak"
  ];

  passthru = { inherit tools; };

  meta = {
    description = "Run each Flatpak app in a libkrun machine of its own";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-app-machine";
  };
}
