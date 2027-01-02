# Each Flatpak app apart from the rest of the computer, under Flatpak's own
# sandbox or in a libkrun machine (docs/app-machines.md): `losos-app-machine`,
# and the `flatpak` that opens apps through it.
#
# Built from src/losos-app-machine. The workspace's Cargo.lock pins every
# crate (workspace.nix).
{
  lib,
  callPackage,
  buildEnv,
  linkFarm,
  makeWrapper,
  writeShellScriptBin,
  writeText,
  losos-workspace,
  bubblewrap,
  dbus,
  flatpak,
  passt,
  podman,
  util-linux,
  waypipe,
  xdg-dbus-proxy,
  xwayland-satellite,
}:

let
  # In a machine, the bus of Flatpak's portal for sandboxes
  # (src/losos-app-machine/src/spawner.rs). The session bus sends those calls
  # here. The portal is the only service on it, and starts once it is asked.
  portalBus = writeText "flatpak-portal-bus.conf" ''
    <!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
     "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
    <busconfig>
      <type>session</type>
      <!-- Required here, though the command line has the real one. -->
      <listen>unix:tmpdir=/tmp</listen>
      <auth>EXTERNAL</auth>
      <servicedir>${
        linkFarm "flatpak-portal-services" {
          "org.freedesktop.portal.Flatpak.service" = writeText "org.freedesktop.portal.Flatpak.service" ''
            [D-BUS Service]
            Name=org.freedesktop.portal.Flatpak
            Exec=${flatpak}/libexec/flatpak-portal
          '';
        }
      }</servicedir>
      <!-- A machine in a virtual machine takes minutes to start the portal.
           Unsaid, it has 25 seconds. -->
      <limit name="service_start_timeout">600000</limit>
      <policy context="default">
        <allow send_destination="*" eavesdrop="true"/>
        <allow eavesdrop="true"/>
        <allow own="*"/>
      </policy>
    </busconfig>
  '';

  # Every program it runs, on the host and in the machine, which sees the
  # same store, and what the machine may ask of the host's kernel.
  tools = buildEnv {
    name = "losos-app-machine-tools";
    pathsToLink = [
      "/bin"
      "/share/losos-app-machine"
    ];
    paths = [
      (callPackage ./crun-app-machines.nix { })
      bubblewrap
      flatpak
      passt
      podman
      util-linux
      waypipe
      xdg-dbus-proxy
      xwayland-satellite
      (linkFarm "app-machine-system-calls" {
        "share/losos-app-machine/system-calls.json" = callPackage ./app-machine-system-calls.nix { };
      })
      (linkFarm "app-menus" {
        "share/losos-app-machine/menus" = callPackage ./app-menus.nix { };
      })
      (writeShellScriptBin "flatpak-portal-bus" ''
        exec ${lib.getExe' dbus "dbus-daemon"} --config-file=${portalBus} --nofork --nopidfile "$@"
      '')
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
    # What the host's Flatpak portal calls Flatpak by.
    mkdir -p $flatpak/libexec
    makeWrapper $out/bin/losos-app-machine $flatpak/libexec/flatpak-for-portal --add-flags portal
  '';
  # Apart, for the computers whose `flatpak` it is to be.
  outputs = [
    "out"
    "flatpak"
  ];

  passthru = { inherit tools; };

  meta = {
    description = "Run each Flatpak app apart from the rest of the computer";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-app-machine";
  };
}
