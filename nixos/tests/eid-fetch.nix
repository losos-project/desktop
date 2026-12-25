# losos-eid-fetch.service's script (eid-signin.nix), with a stand-in for the
# download: `ready`, which starts the eID machine, is written only after one
# that worked.
{ pkgs }:

let
  script =
    download:
    let
      stubbed = pkgs.extend (
        final: _: { losos-eid-fetch = final.writeShellScriptBin "losos-eid-fetch" download; }
      );
      machine = stubbed.nixos (
        { lib, ... }:
        {
          imports = [ ../modules/eid-signin.nix ];
          options.losos.serviceMachines = lib.mkOption { type = lib.types.attrsOf lib.types.anything; };
        }
      );
    in
    machine.config.systemd.services.losos-eid-fetch.serviceConfig.ExecStart;
in
pkgs.runCommand "losos-eid-fetch-ready" { } ''
  export STATE_DIRECTORY=$PWD
  if ${script "exit 1"}; then
    echo "a failed download was reported as done" >&2
    exit 1
  fi
  test ! -e ready
  ${script "touch \"$1/klient\""}
  test -e klient && test -e ready
  touch $out
''
