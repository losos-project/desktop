# Router (docs/router.md): a file opens in the right app, in whichever system
# on this PC has it, and each system's files are a folder here.
{ lib, pkgs, ... }:

let
  router = lib.getExe pkgs.losos-router;

  # Files and folders go to Router. Addresses go where they always went.
  xdg-open = pkgs.writeShellScriptBin "xdg-open" ''
    if [ $# = 1 ] && { [ -e "$1" ] || [[ $1 == file://* ]]; }; then
      exec ${router} open -- "$1"
    fi
    exec ${pkgs.xdg-utils}/bin/xdg-open "$@"
  '';
in
{
  environment.systemPackages = [
    pkgs.losos-router
    (lib.hiPrio xdg-open)
  ];

  # The folder the systems' files are in is there before the first app is, so
  # that a sandbox which has it sees what is opened in it later.
  systemd.user.tmpfiles.rules = [
    "d %t/losos-router 0700"
    "d %t/losos-router/files 0700"
  ];

  # One system's files. The folder stays while the system sleeps, and
  # looking into it wakes the system.
  systemd.user.services."losos-router-files@" = {
    description = "The files of %i";
    # The systems' commands and the fusermount3 that is root's come from the
    # user manager's PATH, which NixOS's default one for a unit would hide.
    enableDefaultPath = false;
    serviceConfig = {
      Type = "exec";
      ExecStart = "${router} hold %i";
      ExecStopPost = "${router} release %i";
      Slice = "session.slice";
    };
  };
}
