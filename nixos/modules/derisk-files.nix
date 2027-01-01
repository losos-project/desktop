# Which derisk the login screen, the sessions and the services that run as root
# start from: its Flatpak's files, or the image's copy (docs/lososd-plugins.md).
# derisk-from-flatpak.nix does the rest.
#
# A lososd plugin (plugins/derisk-files) looks at the installed Flatpak at every
# start, before anything of derisk runs. Whoever can change those files is root
# at the next start, so it counts only if it came from the LosOS remote while
# that had this image's key, if only root can change it, and if it is not older
# than the image's copy. Then /run/losos-derisk/files holds the path of its
# files. Otherwise there is no such file, which means the image's copy.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.flatpak;

  installation = "/var/lib/flatpak";
  folder = "losos-derisk";
  answer = "/run/${folder}/files";

  # The key that the remote is added with (flatpak-losos-remote.nix), without
  # the text around it.
  key = pkgs.runCommand "losos-flatpak-key" { nativeBuildInputs = [ pkgs.gnupg ]; } ''
    mkdir $out
    gpg --homedir $(mktemp -d) --dearmor < ${cfg.key} > $out/losos.gpg
  '';

  manifest = (pkgs.formats.json { }).generate "derisk-files.json" {
    name = "derisk-files";
    description = "Whether derisk may start from its Flatpak";
    files = [
      {
        path = installation;
        access = "ro";
      }
      {
        path = "${key}";
        access = "ro";
      }
      {
        path = "${pkgs.derisk}/share/derisk";
        access = "ro";
      }
      {
        path = "/run/${folder}";
        access = "rw";
      }
    ];
    timers = [ { name = "start"; } ];
    config = {
      inherit answer installation;
      remote = "losos";
      app = "app/org.derisk.Shell/x86_64/stable";
      key = "${key}/losos.gpg";
      image = "${pkgs.derisk}";
    };
  };

  plugins = pkgs.runCommand "derisk-files-plugin" { } ''
    mkdir $out
    cp ${pkgs.lososd-plugins}/derisk-files.wasm $out/
    cp ${manifest} $out/derisk-files.json
  '';
in
{
  config = lib.mkIf (cfg.url != null) {
    systemd.services.losos-derisk-files = {
      description = "Check whether derisk may start from its Flatpak";
      wantedBy = [ "graphical.target" ];
      before = [ "losos-derisk.service" ];
      unitConfig.RequiresMountsFor = installation;
      restartIfChanged = false;
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        # The dash keeps it from being a failed unit, which
        # systemd-boot-check-no-failures counts (boot.nix): without an answer
        # derisk starts from the image, and nothing is wrong with that one. It
        # has no time limit here, as running out of time is a failure in any
        # case. The plugin has one, from its host.
        ExecStart = "-${lib.getExe pkgs.losos-plugin-run} lososd ${builtins.storeDir} ${plugins}";
        RuntimeDirectory = folder;
        RuntimeDirectoryPreserve = true;

        # It reads files that everyone may read, and writes one of its own. The
        # plugin is interpreted, so it makes no machine code (no-jit.nix).
        CapabilityBoundingSet = "";
        NoNewPrivileges = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        ProtectProc = "invisible";
        ProtectClock = true;
        ProtectControlGroups = true;
        ProtectHostname = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        PrivateDevices = true;
        PrivateNetwork = true;
        PrivateTmp = true;
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        RestrictAddressFamilies = "none";
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = "@system-service";
      };
    };
  };
}
