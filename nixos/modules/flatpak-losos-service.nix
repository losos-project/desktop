# How the services of flatpak-losos.nix that install and remove Flatpaks for
# the whole system are made.
{
  config,
  lib,
  pkgs,
}:

{
  # An OCI remote's client asks a service of the session bus how to sign in to
  # the registry, and root has no session. That bus must not answer systemd in
  # the service's place, so only `say` knows where systemd listens.
  script =
    name: text:
    pkgs.writeShellApplication {
      inherit name;
      runtimeInputs = [
        config.services.flatpak.package
        config.systemd.package
        pkgs.coreutils
        pkgs.dbus
        pkgs.findutils
        pkgs.gnugrep
        pkgs.gnused
      ];
      text = ''
        if [ -z "''${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
          SYSTEMD_LISTENS=''${NOTIFY_SOCKET:-} exec env -u NOTIFY_SOCKET dbus-run-session "$0"
        fi
        say() {
          [ -z "''${SYSTEMD_LISTENS:-}" ] ||
            NOTIFY_SOCKET=$SYSTEMD_LISTENS systemd-notify --status="$1" || true
        }
        # Flatpak's lines go to the journal, except for how far it is, which
        # becomes the service's status, as systemd-sysupdate has one: the top
        # bar shows it (indicators.nix).
        progress() {
          local line this all percent said=
          while IFS= read -r line; do
            if [[ $line =~ ^(Installing|Updating)(" "([0-9]+)/([0-9]+))?…(.*" "([0-9]+)%)? ]]; then
              this=''${BASH_REMATCH[3]:-1} all=''${BASH_REMATCH[4]:-1}
              percent=$((((this - 1) * 100 + ''${BASH_REMATCH[6]:-0}) / all))
              [ "$percent" = "$said" ] || say "Updating the system's apps ($percent% complete)."
              said=$percent
            else
              printf '%s\n' "$line"
            fi
          done
          [ -z "$said" ] || say ""
        }
        install() {
          LC_ALL=C.UTF-8 timeout 1h flatpak install --system --assumeyes --no-auto-pin "$@" | progress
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
      # systemd-notify is a process of its own.
      NotifyAccess = "all";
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
