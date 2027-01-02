# The Flatpaks that come with the system: derisk's apps and Danube from the
# LosOS remote (flatpak-losos.nix) and the LosOS app from its own (losos-app.nix). They are
# installed for everyone, updated at every start and once a day, and nobody
# can remove them (flatpak-losos-rules.nix).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.flatpak;
  inherit (import ./flatpak-losos-service.nix { inherit config lib pkgs; }) script service;
  remotes = lib.filterAttrs (_: apps: apps != [ ]) cfg.apps;

  # Compatibility has a page for each of these, which were apps before it.
  gone = map (name: "org.derisk.${name}") (
    lib.splitString " " "android fedora homeview ios ipados macos macos-arm64 tvos ubuntu watchos windows"
  );
  removal = ''
    installed=$(flatpak list --system --app --columns=application)
    for app in ${toString gone}; do
      ! grep -qxF "$app" <<< "$installed" || flatpak uninstall --system --noninteractive "$app" || true
    done
  '';

  # Until the ones that the remote has are there, so a computer first started
  # offline gets them once it has a network. A slow update channel can lack an
  # app, and Flatpak installs none of them when one is missing.
  installer =
    remote: apps:
    let
      wanted = pkgs.writeText "${remote}-flatpak-apps" (lib.concatLines apps);
    in
    script "${remote}-flatpak-apps" ''
      ${lib.optionalString (remote == "losos") removal}
      wait=30
      while flatpak remotes --system --columns=name | grep -qx ${remote}; do
        if offered=$(flatpak remote-ls --system --app --columns=application ${remote}); then
          mapfile -t offered < <(grep -xFf ${wanted} <<< "$offered")
          [ "''${#offered[@]}" != 0 ] || exit 0
          ! install --or-update ${remote} "''${offered[@]}" || exit 0
        fi
        sleep "$wait"
        wait=$((wait < 480 ? wait * 2 : 900))
      done
    '';
in
{
  imports = [ ./indicators.nix ];

  options.losos.flatpak.apps = lib.mkOption {
    type = lib.types.attrsOf (lib.types.listOf lib.types.str);
    default = { };
    example = {
      losos-app = [ "us.dasmat.losos.companion" ];
    };
    description = ''
      The apps installed for the whole system, by the remote they come from.
      Nobody can remove them, or take them from another remote
      (flatpak-losos-rules.nix). The system has none while
      `losos.flatpak.url` is null.
    '';
  };

  config = lib.mkIf (cfg.url != null) {
    losos.flatpak.apps.losos = lib.mkDefault (
      map (name: "org.derisk.${name}") [
        "Shell"
        "agent"
        "calculator"
        "compatibility"
        "editor"
        "files"
        "machines"
        "monitor"
        "settings"
        "store"
        "terminal"
        "viewer"
      ]
      ++ [ "org.losos.Danube" ]
    );

    # The Store has the same icon for the updates it makes itself.
    losos.indicators.app-updates = {
      units = map (remote: "flatpak-${remote}-install.service") (lib.attrNames remotes);
      states = [
        {
          status = "Updating";
          label = "Downloading app updates";
          svg = ./indicators/app-updates.svg;
        }
      ];
      opens = {
        app = "org.derisk.store";
        action = "installed";
      };
    };

    systemd.services = lib.mapAttrs' (
      remote: apps:
      lib.nameValuePair "flatpak-${remote}-install" (
        service "Install the system's apps from the Flatpak remote ${remote}" (installer remote apps)
      )
    ) remotes;
    systemd.timers = lib.mapAttrs' (
      remote: _:
      lib.nameValuePair "flatpak-${remote}-install" {
        wantedBy = [ "timers.target" ];
        timerConfig = {
          OnCalendar = "daily";
          RandomizedDelaySec = "6h";
          Persistent = true;
        };
      }
    ) remotes;
  };
}
