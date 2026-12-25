# The installer's backend, `losos-installer serve`, as derisk's session starts
# it (livepatch.nix): the programs it runs, and the keyring it trusts.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  systemd = config.systemd.package;

  # systemd-sysupdate is a libexec program, not one on PATH.
  sysupdateBin = pkgs.linkFarm "systemd-sysupdate-bin" [
    {
      name = "bin/systemd-sysupdate";
      path = "${systemd}/lib/systemd/systemd-sysupdate";
    }
  ];

  # The backend, with what it runs on PATH, and LosOS's keyring as the only
  # one systemd-pull accepts (modules/update.nix). Not the service's `path`:
  # derisk starts in the session PAMName= opens, whose pam_env sets PATH to
  # the system profile's, and a release-disk install stopped at "gpg: No such
  # file or directory". Everything the backend runs inherits these.
  backend = pkgs.writeShellScript "losos-installer-serve" ''
    export PATH=${
      lib.makeBinPath [
        systemd
        sysupdateBin
        pkgs.coreutils
        pkgs.util-linux
        # repart formats the ESP and copies Limine into it with these.
        pkgs.dosfstools
        pkgs.mtools
        # systemd-pull checks SHA256SUMS.gpg with gpg itself, and the
        # installer does the same for a release disk.
        pkgs.gnupg
        # An online install's files, fetched over one connection per
        # hardware thread into a scratch partition on the target disk,
        # which repart formats with mkfs.ext4 (src/losos-installer's
        # stage.rs).
        pkgs.aria2
        # Pull the release OCI artifact directly from GHCR, without a proxy.
        pkgs.oras
        # Unpack the XZ update archive directly on the target disk.
        pkgs.xz
        pkgs.gnutar
        pkgs.bash
        pkgs.e2fsprogs
        # /home over several disks (spread.rs).
        pkgs.btrfs-progs
        # Tear down LVM and LUKS on the install target before repart (install.rs).
        pkgs.lvm2
        pkgs.cryptsetup
      ]
    }:$PATH
    export SYSTEMD_OPENPGP_KEYRING=/etc/systemd/import-pubring.pgp
    exec ${lib.getExe pkgs.losos-installer} "$@"
  '';
in
{
  losos.installer.livepatch.backend = backend;
}
