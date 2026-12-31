# How the services of flatpak-losos.nix that install and remove Flatpaks for
# the whole system are made.
{
  config,
  lib,
  pkgs,
}:

{
  # An OCI remote's client asks a service of the session bus how to sign in to
  # the registry, and root has no session.
  script =
    name: text:
    pkgs.writeShellApplication {
      inherit name;
      runtimeInputs = [
        config.services.flatpak.package
        pkgs.coreutils
        pkgs.dbus
        pkgs.findutils
        pkgs.gnugrep
        pkgs.gnused
      ];
      text = ''
        [ -n "''${DBUS_SESSION_BUS_ADDRESS:-}" ] || exec dbus-run-session "$0"
        install() {
          timeout 1h flatpak install --system --noninteractive --no-auto-pin "$@"
        }
        ${text}
      '';
    };

  service = description: program: {
    inherit description;
    wantedBy = [ "multi-user.target" ];
    wants = [ "network-online.target" ];
    after = [
      "flatpak-losos.service"
      "flatpak-losos-app.service"
      "network-online.target"
    ];
    serviceConfig = {
      # Started once it runs, so nothing waits for the download, and the dash
      # keeps it from being a failed unit, which
      # systemd-boot-check-no-failures counts (boot.nix).
      Type = "exec";
      ExecStart = "-${lib.getExe program}";
      # NVIDIA's driver is unpacked in a sandbox while it installs, which
      # leaves room for no stricter settings.
      ProtectSystem = "strict";
      ReadWritePaths = "/var/lib/flatpak";
      ProtectHome = true;
      PrivateTmp = true;
      NoNewPrivileges = true;
    };
  };
}
