# The LosOS Flatpak remote, the hardened runtimes from it, and derisk's apps
# (docs/flatpak-remote.md).
#
# The remote has Flathub's runtimes under Flathub's own IDs, with the
# hardened allocator preloaded. It outranks Flathub, and Flatpak takes a
# runtime an app needs from the first remote that has it, so an app from any
# remote gets the hardened one. While the remote cannot be reached, that is
# Flathub's, and losos-flatpak-runtimes replaces it afterwards.
#
# derisk and its apps are installed from it for the whole system. The session
# and the menu keep the image's own.
#
# The images are on GHCR. The list of them and their signatures are part of
# the documentation site (website/flatpak-index.js).
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.flatpak;
  flatpak = config.services.flatpak.package;

  # An OCI remote's client asks a service of the session bus how to sign in to
  # the registry, and root has no session.
  script =
    name: text:
    pkgs.writeShellApplication {
      inherit name;
      runtimeInputs = [
        flatpak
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

  # Until all of them are there, so a computer first started offline gets
  # them once it has a network.
  apps = script "losos-flatpak-apps" ''
    wait=30
    while flatpak remotes --system --columns=name | grep -qx losos; do
      ! install --or-update losos ${lib.escapeShellArgs cfg.apps} || exit 0
      sleep "$wait"
      wait=$((wait < 480 ? wait * 2 : 900))
    done
  '';

  runtimes = script "losos-flatpak-runtimes" ''
    from() {
      flatpak list --system --runtime --all --columns=ref,origin | grep -P "\t$1\$" | cut -f1 || true
    }

    offered=$(flatpak remote-ls --system --all --runtime --columns=ref losos | sed 's|^runtime/||')
    for origin in flathub flatpark; do
      for ref in $(from "$origin"); do
        ! grep -qxF "$ref" <<< "$offered" || install --reinstall losos "$ref" || true
      done
    done

    # What the remote does not carry: the translations, of which Flatpak
    # takes the languages of this system, and NVIDIA's driver for the card.
    extras=()
    for ref in $(from losos | grep '\.Platform/'); do
      IFS=/ read -r id arch branch <<< "$ref"
      extras+=("$id.Locale/$arch/$branch")
    done
    for driver in $(flatpak --gl-drivers | grep '^nvidia-' || true); do
      extras+=("org.freedesktop.Platform.GL.$driver/x86_64/1.4")
    done
    installed=$(flatpak list --system --runtime --all --columns=ref)
    for ref in "''${extras[@]}"; do
      grep -qxF "$ref" <<< "$installed" || install flathub "$ref" || true
    done
  '';

  # Only root can remove the hardened runtimes (flatpak-losos-rules.nix), so
  # nobody else clears away the ones no app uses. Not while something is being
  # installed: its runtime is there before the app that uses it.
  clean = script "losos-flatpak-clean" ''
    [ -z "$(find /var/lib/flatpak/.changed -mmin -60)" ] || exit 0
    flatpak uninstall --system --unused --noninteractive
  '';

  service = description: program: {
    inherit description;
    wantedBy = [ "multi-user.target" ];
    wants = [ "network-online.target" ];
    after = [
      "flatpak-losos.service"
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
in
{
  imports = [
    ./flatpak-losos-permissions.nix
    ./flatpak-losos-rules.nix
    ./system-first.nix
  ];

  options.losos.flatpak.url = lib.mkOption {
    type = lib.types.nullOr lib.types.str;
    default = if config.losos.docs.url == null then null else "${config.losos.docs.url}/flatpak";
    defaultText = lib.literalExpression ''"''${config.losos.docs.url}/flatpak"'';
    example = "https://example.org/flatpak";
    description = ''
      Where the LosOS Flatpak remote's list of images and their signatures
      are. The system has no such remote when this is null.
    '';
  };

  options.losos.flatpak.apps = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    default = map (name: "org.derisk.${name}") [
      "Shell"
      "agent"
      "android"
      "calculator"
      "editor"
      "files"
      "machines"
      "macos"
      "monitor"
      "settings"
      "store"
      "terminal"
      "viewer"
      "windows"
    ];
    description = ''
      The apps of the LosOS remote installed for the whole system. Nobody can
      remove them (flatpak-losos-rules.nix).
    '';
  };

  config = lib.mkIf (cfg.url != null) {
    systemd.services.flatpak-losos = {
      description = "Add the LosOS Flatpak remote";
      wantedBy = [ "multi-user.target" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        PrivateNetwork = true;
        ExecStart = lib.concatStringsSep " " [
          "${flatpak}/bin/flatpak remote-add --system --if-not-exists --prio=2 --title=LosOS"
          "--gpg-import=${./losos-gpgkey.asc} --signature-lookaside=${cfg.url}/signatures"
          "losos oci+${cfg.url}/"
        ];
      };
    };

    # At every start, and whenever something was installed or updated.
    systemd.paths.flatpak-losos-runtimes = {
      wantedBy = [ "multi-user.target" ];
      pathConfig.PathChanged = "/var/lib/flatpak/.changed";
    };
    systemd.services.flatpak-losos-runtimes = service "Give installed Flatpak apps the hardened runtimes" runtimes;
    systemd.timers.flatpak-losos-clean = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnCalendar = "daily";
        RandomizedDelaySec = "6h";
        Persistent = true;
      };
    };
    systemd.services.flatpak-losos-clean = service "Remove Flatpak runtimes no app uses" clean // {
      wantedBy = [ ];
    };
    systemd.services.flatpak-losos-install = lib.mkIf (cfg.apps != [ ]) (
      service "Install derisk's apps from the LosOS Flatpak remote" apps
    );
  };
}
