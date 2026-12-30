# Which apps work on LosOS, for the Store (docs/app-trial.md): the runtime
# org.losos.AppResults from the LosOS remote (flatpak-losos.nix), with a branch
# for each platform's apps, whose only file the Store reads. Flatpak checks its signature and keeps the last one
# for when there is no network, and no server learns which apps are looked at.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  flatpak = config.services.flatpak.package;
  results = pkgs.writeShellApplication {
    name = "losos-flatpak-app-results-update";
    runtimeInputs = [
      flatpak
      pkgs.coreutils
      pkgs.dbus
    ];
    # The registry's client needs a session bus, as in flatpak-losos.nix. No
    # app uses this runtime, so without the pin losos-flatpak-clean and
    # `flatpak uninstall --unused` would remove it.
    text = ''
      [ -n "''${DBUS_SESSION_BUS_ADDRESS:-}" ] || exec dbus-run-session "$0"
      status=0
      for platform in linux android; do
        ref=runtime/org.losos.AppResults/x86_64/$platform
        flatpak pin --system "$ref"
        timeout 10m flatpak install --system --noninteractive --or-update losos "$ref" || status=1
      done
      exit "$status"
    '';
  };
in
{
  config = lib.mkIf (config.losos.flatpak.url != null) {
    systemd.services.flatpak-app-results = {
      description = "Get which apps work on LosOS";
      wants = [ "network-online.target" ];
      after = [
        "flatpak-losos.service"
        "network-online.target"
      ];
      serviceConfig = {
        Type = "exec";
        # No failure of the system's: the Store shows what is there.
        ExecStart = "-${lib.getExe results}";
        ProtectSystem = "strict";
        ReadWritePaths = "/var/lib/flatpak";
        ProtectHome = true;
        PrivateTmp = true;
        NoNewPrivileges = true;
      };
    };
    systemd.timers.flatpak-app-results = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnActiveSec = "5min";
        OnCalendar = "daily";
        RandomizedDelaySec = "3h";
        Persistent = true;
      };
    };
  };
}
