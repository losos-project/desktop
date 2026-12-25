# What people add to the ad blocker themselves (adblock.nix, docs/adblock.md):
# `losos-adblock allow|list|server add|remove`, for an administrator, through
# losos-admin-call (admin-call.nix).
#
# The files belong to the forwarder's user, so root only drops to that user
# and starts the update: it opens nothing in a folder a service writes to.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  command = pkgs.writeShellApplication {
    name = "losos-adblock-own";
    runtimeInputs = [
      pkgs.losos-adblock
      pkgs.systemd
      pkgs.util-linux
    ];
    text = ''
      # Only what went wrong: this is all somebody waiting for it sees.
      export RUST_LOG=warn
      adblock() {
        setpriv --reuid=losos-adblock --regid=losos-adblock --clear-groups losos-adblock "$@"
      }
      adblock "$@"
      case $1 in
        allow) adblock compile ;;
        # With the network, which this service has not.
        list) systemctl start losos-adblock-update.service ;;
        # The forwarder sees its servers change by itself.
        server) ;;
      esac
      adblock "$1"
    '';
  };
in
{
  config = lib.mkIf config.losos.adblock.enable {
    losos.adminCalls.losos-adblock = {
      command = lib.getExe command;
      verbs = [
        "allow"
        "list"
        "server"
      ];
      purpose = "change what the ad blocker blocks and which DNS servers it asks";
    };
  };
}
