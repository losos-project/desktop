# Adding a network share (shares-machine.nix, docs/files-machine.md), as
# someone at the machine meets it. alice is an administrator signed in on a
# terminal. `losos-shares add` starts the network shares machine for her once
# she has given her password, and keeps the user and password of the share.
#
# The machine is a stand-in, a unit that takes a moment to start, and so is
# losos-vm-call in front of it.
{ common }:

{ ... }:

{
  name = "losos-desktop-shares-add";

  # The OS's own programs, from its overlay: the derivations the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      stub = lib.mkOption {
        type = lib.types.attrsOf lib.types.anything;
        default = { };
      };
    in
    {
      imports = [
        common.nixosModules.system-control
        ../modules/system-control.nix
        ../modules/shares-machine.nix
      ];
      options.losos = {
        busyboxGuests = stub;
        serviceMachines = stub;
        vmCalls = stub;
      };

      config = {
        nixpkgs.overlays = [
          (import ../pkgs)
          (final: _: {
            # Reads whatever is piped into it before it knows whether anyone
            # answers, as the real one does.
            losos-vm-call = final.writeShellScriptBin "losos-vm-call" ''
              [ -t 0 ] || input=$(cat)
              systemctl -q is-active losos-service-machine-sys-shares || exit 1
              if [ "$2" = shares-add ]; then
                printf '%s\n%s\n' "$4" "$input" > "/var/lib/stand-in/$3"
              fi
            '';
          })
        ];

        users.users.alice = {
          isNormalUser = true;
          extraGroups = [ "wheel" ];
          password = "correct-horse";
        };
        services.getty.autologinUser = "alice";

        losos.machines.shares.enable = true;
        systemd.tmpfiles.rules = [ "d /var/lib/stand-in 1777 - - -" ];
        systemd.services = {
          losos-network-links.script = "true";
          losos-shares-host.enable = false;
          losos-service-machine-sys-shares = {
            script = "sleep 3";
            serviceConfig = {
              Type = "oneshot";
              RemainAfterExit = true;
            };
          };
        };
      };
    };

  testScript = ''
    stop = "systemctl stop losos-service-machine-sys-shares"

    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds("pgrep -u alice -t tty1 bash")

    with subtest("a share needs an administrator while its machine is off"):
        output = machine.fail(
            "printf 'ada\\nsecret\\n' | runuser -u alice -- losos-shares add Refused smb://nas/refused 2>&1"
        )
        assert "administrator" in output, output
        machine.fail("test -e /var/lib/stand-in/Refused")

    with subtest("losos-shares add starts the machine and keeps the piped user and password"):
        machine.succeed("printf 'ada\\nsecret\\n' | losos-shares add Photos smb://nas/photos")
        kept = machine.succeed("cat /var/lib/stand-in/Photos")
        assert kept.splitlines() == ["smb://nas/photos", "ada", "secret"], kept
        machine.succeed("test -e /var/lib/losos-shares/added")

    with subtest("no password is asked for once the machine runs"):
        machine.succeed(
            "printf 'ada\\nother\\n' | runuser -u alice -- losos-shares add Music smb://nas/music"
        )
        kept = machine.succeed("cat /var/lib/stand-in/Music")
        assert kept.splitlines() == ["smb://nas/music", "ada", "other"], kept

    with subtest("in a terminal it asks an administrator, then for the share's user and password"):
        machine.succeed(stop)
        machine.succeed("dmesg -n 1")
        machine.send_chars("clear; losos-shares add Films smb://nas/films\n")
        machine.wait_until_tty_matches("1", "Password:")
        machine.send_chars("correct-horse\n")
        machine.wait_until_tty_matches("1", "User \\(empty for none\\):")
        machine.send_chars("ada\n")
        machine.wait_until_tty_matches("1", "none\\): ada\\s+Password:")
        machine.send_chars("typed\n")
        machine.wait_until_succeeds("test -e /var/lib/stand-in/Films")
        kept = machine.succeed("cat /var/lib/stand-in/Films")
        assert kept.splitlines() == ["smb://nas/films", "ada", "typed"], kept
        assert "typed" not in machine.get_tty_text("1")
  '';
}
