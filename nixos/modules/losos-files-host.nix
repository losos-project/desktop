# The host's half of a machine that serves files, the files machine
# (files-machine.nix) or the network shares machine (shares-machine.nix):
# losos-files-host.sh, with the machine and its calls named.
{
  lib,
  pkgs,
  # The machine, and the name its calls and its state start with.
  machine,
  kind,
  # What else to let go of when another person comes to the screen.
  leave ? ":",
  # Where Files sees that a volume without a name came or went, if it does.
  unnamed ? "",
  extraInputs ? [ ],
}:

let
  # sshfs's "ssh": the volume's sftp-server in the machine, on stdio.
  sftp = pkgs.writeShellScript "losos-${kind}-sftp" ''
    exec ${lib.getExe pkgs.losos-vm-call} call ${kind}-sftp "$LOSOS_FILES_NAME"
  '';
in
# The host's half: every volume the machine lists, mounted for the
# person whose session is in front, as theirs, and nothing once the
# machine stops.
pkgs.writeShellApplication {
  name = "losos-${kind}-host";
  runtimeInputs = extraInputs ++ [
    pkgs.acl
    pkgs.losos-vm-call
    pkgs.sshfs
    pkgs.fuse3
    pkgs.gnugrep
    pkgs.gnused
    pkgs.coreutils
    pkgs.systemd
    pkgs.util-linux
  ];
  text =
    builtins.replaceStrings
      [
        "@machine@"
        "@sftp@"
        "@list@"
        "@state@"
        "@leave@"
        "@unnamed@"
      ]
      [
        machine
        "${sftp}"
        "${kind}-list"
        "/run/losos-${kind}"
        leave
        (lib.escapeShellArg unnamed)
      ]
      (builtins.readFile ./losos-files-host.sh);
}
