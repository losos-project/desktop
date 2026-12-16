# flatkvm: runs one Flatpak app in a machine of its own. `flatkvm run --losos
# <app>` copies the Flatpak machine (docs/hypervisor.md, "One machine per
# app"), starts the copy through libvirt's own protocol (derisk-libvirt) and
# shuts it down when the app ends; the mode without --losos is flatkvm's
# own, Debian-template one.
{
  lib,
  rustPlatform,
  pkg-config,
  makeWrapper,
  python3,
  xcbproto,
  dbus,
  libxcb,
  qemu-utils,
  source,
}:

rustPlatform.buildRustPackage {
  pname = "flatkvm";
  version = "0.1.6";

  src = lib.cleanSourceWith {
    name = "flatkvm-source";
    src = source;
    # pm-plugin/ is a workspace of its own, built for wasm32 by nix/pm-plugin.nix
    # of that repository; none of it is this binary.
    filter = path: _type: !(lib.hasInfix "/pm-plugin" path);
  };

  cargoHash = "sha256-twdEAlY7qurba52/roYUDzBo+JgqsEM6Qk63nkvxPgs=";

  # The xcb crate generates its bindings from the XCB protocol's XML with
  # a Python script, at build time.
  nativeBuildInputs = [
    pkg-config
    makeWrapper
    python3
    xcbproto
  ];
  # The Debian-template mode's D-Bus notification relay and X11 clipboard.
  buildInputs = [
    dbus
    libxcb
  ];

  # qemu-img makes the disks a machine sits on.
  postInstall = ''
    wrapProgram $out/bin/flatkvm --prefix PATH : ${lib.makeBinPath [ qemu-utils ]}
  '';

  meta = {
    description = "Run a Flatpak app in a virtual machine of its own, through libvirt";
    license = lib.licenses.gpl3Plus;
    mainProgram = "flatkvm";
  };
}
