# xdg-desktop-portal-derisk, derisk's portal backend, with what starts it: the
# dialogs an app's request opens, and the passwords that the keyring and GPG
# ask for. derisk's package has it too. On its own, it is for the machines,
# which have no session of derisk's (guest/common.nix).
{
  lib,
  rustPlatform,
  # What every build of derisk shares (../derisk.nix), and derisk-gpui, which
  # draws the dialogs.
  build,
  gpui,
}:

rustPlatform.buildRustPackage (
  build
  // {
    pname = "derisk-portal";

    cargoBuildFlags = [
      "-p"
      "derisk-portal"
    ];
    cargoTestFlags = [
      "-p"
      "derisk-portal"
    ];

    postInstall = ''
      # It looks for derisk-gpui beside its own executable.
      ln -s ${gpui}/bin/derisk-gpui $out/bin/derisk-gpui

      # xdg.portal links share/xdg-desktop-portal from extraPortals and
      # configPackages, and D-Bus wants an absolute Exec=.
      data=crates/derisk-portal/data
      install -Dm644 -t $out/share/xdg-desktop-portal/portals $data/portal/derisk.portal
      install -Dm644 -t $out/share/xdg-desktop-portal $data/portal/derisk-portals.conf
      install -Dm644 -t $out/share/dbus-1/services $data/dbus-1/services/*
      install -Dm644 -t $out/lib/systemd/user $data/systemd/user/*
      # SystemdService= names a unit and stays as it is.
      for service in $out/share/dbus-1/services/*; do
        substituteInPlace $service \
          --replace-fail "Exec=xdg-desktop-portal-derisk" "Exec=$out/bin/xdg-desktop-portal-derisk"
      done
      substituteInPlace $out/lib/systemd/user/* \
        --replace-fail "ExecStart=xdg-desktop-portal-derisk" "ExecStart=$out/bin/xdg-desktop-portal-derisk"
    '';

    meta = {
      description = "derisk's portal backend: the dialogs apps ask for, and the prompts for passwords";
      homepage = "https://github.com/dasmatus/derisk";
      license = lib.licenses.gpl3Only;
      platforms = lib.platforms.linux;
      mainProgram = "xdg-desktop-portal-derisk";
    };
  }
)
