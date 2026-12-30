# The LosOS Flatpak remote, and derisk installed from it system-wide
# (docs/flatpak-remote.md).
#
# The remote is an OCI remote served by the proxy at /flatpak/, out of
# GHCR (tools/flatpak-runtime, tools/flatpak-build in this tree; the same
# scripts in derisk's tree upload derisk's apps beside these). It carries
# the runtime under Flathub's own ID, org.freedesktop.Platform//25.08,
# patched: /dev/kvm by default and the hardened allocator preloaded. So
# the ID resolves to this remote's copy first, the remote is added at a
# higher priority than Flathub's — an app from any remote then runs on
# the patched runtime, because flatpak installs a missing runtime from
# the highest-priority remote that has it.
#
# derisk and its core apps are installed with it, system-wide
# (--system, /var/lib/flatpak), at first boot and kept current by
# flatpak-losos-install. They are in addition to the image's own derisk,
# which the session runs: the Flatpak copies are what a person installs
# again, updates, or takes to another desktop, and on this OS they are
# here before anyone asks. A system install of a Flatpak the image
# already runs could not be allowed to replace it, and does not: the
# session, the portal and the system units stay the image's.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib) mkOption types;
  cfg = config.losos.flatpak;
  flatpak = config.services.flatpak.package;

  # What system mode installs: the patched runtime, derisk itself and
  # every core app, terminal and agent (nixos/pkgs/flatpak/apps.nix).
  deriskApps = [
    "org.freedesktop.Platform//25.08"
    "org.derisk.Shell"
    "org.derisk.files"
    "org.derisk.settings"
    "org.derisk.editor"
    "org.derisk.viewer"
    "org.derisk.calculator"
    "org.derisk.monitor"
    "org.derisk.store"
    "org.derisk.machines"
    "org.derisk.android"
    "org.derisk.windows"
    "org.derisk.macos"
    "org.derisk.ios"
    "org.derisk.ipados"
    "org.derisk.watchos"
    "org.derisk.terminal"
    "org.derisk.agent"
  ];

  install = pkgs.writeShellApplication {
    name = "losos-flatpak-install";
    runtimeInputs = [
      config.services.flatpak.package
      pkgs.coreutils
      pkgs.gnugrep
    ];
    text = ''
      wait=30
      refs="${lib.concatStringsSep " " cfg.apps}"
      while flatpak remotes --system --columns=name | grep -qx losos; do
        # A network can take a connection and then say nothing.
        timeout 3600 flatpak install --system --noninteractive \
          --or-update losos $refs && exit 0
        sleep "$wait"
        wait=$((wait < 480 ? wait * 2 : 900))
      done
    '';
  };
in
{
  options.losos.flatpak = {
    enable = lib.mkOption {
      type = types.bool;
      default = false;
      description = ''
        Add the LosOS Flatpak remote and install derisk and its core
        apps from it system-wide. The image enables it when it was
        built for a proxy (nixos/desktop.nix).
      '';
    };

    remoteUrl = mkOption {
      type = types.str;
      default = "";
      example = "https://proxy.example/flatpak/";
      description = ''
        Where the LosOS OCI remote is served: the proxy's /flatpak/,
        out of GHCR. `oci+` is added here, not by the caller.
      '';
    };

    apps = mkOption {
      type = types.listOf types.str;
      default = deriskApps;
      description = "Refs flatpak-losos-install keeps installed system-wide.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = cfg.remoteUrl != "";
        message = "losos.flatpak.enable needs losos.flatpak.remoteUrl (the proxy's /flatpak/).";
      }
    ];

    systemd.services.flatpak-losos = {
      description = "Add the LosOS Flatpak remote";
      wantedBy = [ "multi-user.target" ];
      after = [ "systemd-tmpfiles-setup.service" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        PrivateNetwork = true;
        # KVM by default, for every app: a runtime cannot grant devices
        # (its metadata's [Context] is not inherited), but a global
        # override can, and --system makes it everyone's. An app that
        # must not use KVM overrides it back for itself.
        ExecStart = [
          "${flatpak}/bin/flatpak remote-add --system --if-not-exists --prio=2 --title=LosOS --gpg-import=${./losos-gpgkey.asc} losos oci+${cfg.remoteUrl}"
          "${flatpak}/bin/flatpak override --system --device=kvm"
        ];
      };
    };

    systemd.services.flatpak-losos-install = {
      description = "Install derisk and its core apps from the LosOS Flatpak remote, system-wide";
      wants = [ "network-online.target" ];
      after = [
        "flatpak-losos.service"
        "network-online.target"
      ];
      wantedBy = [ "multi-user.target" ];
      serviceConfig = {
        # As the catalogue units: started once it runs, nothing waits
        # for the download, and a miss is retried inside, not as a
        # failed unit the boot check counts.
        Type = "exec";
        ExecStart = "-${lib.getExe install}";
        CapabilityBoundingSet = "CAP_DAC_OVERRIDE";
        NoNewPrivileges = true;
        ProtectSystem = "strict";
        ReadWritePaths = "/var/lib/flatpak";
        TemporaryFileSystem = "/run";
        BindReadOnlyPaths = [
          "-/run/nscd"
          "-/run/systemd/resolve"
        ];
        ProtectHome = true;
        PrivateTmp = true;
        PrivateDevices = true;
        ProtectKernelTunables = true;
        ProtectKernelModules = true;
        ProtectControlGroups = true;
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_UNIX"
        ];
        RestrictNamespaces = true;
        LockPersonality = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [ "@system-service" ];
      };
    };
  };
}
