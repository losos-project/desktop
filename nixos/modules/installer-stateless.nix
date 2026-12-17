# What the installer ISO carries to install LosOS's layout
# (losos.storage.stateless), offline, as LosOS's installer does: the
# manifest src/losos-installer/src/stateless/ reads, which names, and so puts
# in the medium's store, everything an install runs.
#
#   systems   one installed closure per firmware and unlock, which
#             `nixos-install --system` copies from the medium's store;
#   disko     one disko script per drive count, firmware and unlock, for
#             drives at fixed names under `links` that the installer points
#             at the drives picked (a script names its drives, which only
#             the person at the keyboard knows);
#   source    this flake, laid at /persist/etc/nixos for rebuild.nix, with
#             the install-target.nix the installer writes into it.
#
# A closure built for drives at those names is the machine's own: disko
# mounts by partition label, so only GRUB's BIOS target names a drive, and
# the installed system's first rebuild reads the real names from its
# install-target.nix. Off, there is no manifest and the ISO installs the
# image (installer.nix).
{
  config,
  lib,
  pkgs,
  extendModules,
  ...
}:

let
  cfg = config.losos.storage;
  host = pkgs.stdenv.hostPlatform;
  persist = config.losos.common.disko.persist;

  links = "/dev/losos-install";
  # The page picks one disk for now (docs/installer.md). Each count more is
  # one more script per firmware here, and an evaluation of this system each.
  maxDrives = 1;
  firmwares = [ false ] ++ lib.optional host.isx86_64 true;
  drivesOf = n: map (i: "${links}/drive${toString i}") (lib.range 0 (n - 1));

  # This system with one machine's settings, as its install-target.nix
  # would set them.
  variant =
    {
      drives,
      bios,
      tpm,
    }:
    (extendModules {
      modules = [
        {
          losos.storage = {
            drives = lib.mkForce (drivesOf drives);
            bios = lib.mkForce bios;
            tpm = lib.mkForce tpm;
          };
        }
      ];
    }).config;

  # Every evaluation is the whole desktop's, so the scripts come from the
  # systems' own where they can.
  configs = lib.listToAttrs (
    lib.concatMap (
      bios:
      map
        (
          tpm:
          lib.nameValuePair "${lib.boolToString bios}-${lib.boolToString tpm}" (variant {
            inherit bios tpm;
            drives = 1;
          })
        )
        [
          true
          false
        ]
    ) firmwares
  );
  configOf =
    bios: tpm: drives:
    if drives == 1 then
      configs."${lib.boolToString bios}-${lib.boolToString tpm}"
    else
      variant { inherit bios tpm drives; };

  systems = lib.concatMap (
    bios:
    map
      (tpm: {
        inherit bios tpm;
        path = (configOf bios tpm 1).system.build.toplevel;
      })
      [
        true
        false
      ]
  ) firmwares;

  # The unlock does not change how the disk is formatted, but it is in the
  # script's settings, so each system takes its own.
  disko = lib.concatMap (
    bios:
    lib.concatMap
      (
        tpm:
        map (drives: {
          inherit bios tpm drives;
          path = (configOf bios tpm drives).system.build.diskoScript;
        }) (lib.range 1 maxDrives)
      )
      [
        true
        false
      ]
  ) firmwares;

  # A local `cargo build` leaves target/ beside the sources.
  source = lib.cleanSourceWith {
    name = "losos-desktop-source";
    src = lib.cleanSource ../..;
    filter =
      path: _:
      !(lib.elem (baseNameOf path) [
        "target"
        "result"
      ]);
  };

  manifest = pkgs.writeText "losos-installer-stateless.json" (
    builtins.toJSON {
      arch = host.parsed.cpu.name;
      # nixos-install brings nixos-enter; nix copies the closure, git lays
      # the flake, systemd-cryptenroll seals the TPM2 token.
      path = lib.makeBinPath [
        pkgs.nixos-install
        config.nix.package
        pkgs.git
        pkgs.coreutils
        pkgs.util-linux
        config.systemd.package
      ];
      source = "${source}";
      registration = "${
        pkgs.closureInfo { rootPaths = map (s: s.path) systems ++ [ source ]; }
      }/registration";
      mount = "/mnt";
      persist = lib.removePrefix "/" persist.mountpoint;
      keyfile = persist.encryption.passwordFile;
      luks = "/dev/${persist.volumeGroup}/persist";
      inherit links systems disko;
    }
  );
in
{
  system.build.installerStateless = if cfg.stateless then manifest else null;
}
