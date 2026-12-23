# Administration without root (system-control.nix, admin-call.nix,
# docs/privileges.md), as someone at the machine meets it. alice is an
# administrator signed in on a terminal: systemctl refuses her,
# `losos-system` asks for her password and then starts the unit, and
# `losos-vpn`, which hands over a WireGuard file, changes the VPN through
# losos-admin-call once polkit allows it. bob, whom polkit does not allow,
# changes nothing.
{ common }:

{ ... }:

{
  name = "losos-desktop-admin-call";

  # losos-admin-call and losos-vpn from the OS's overlay: the derivations
  # the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [
        common.nixosModules.system-control
        ../modules/system-control.nix
        ../modules/admin-call.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
        password = "correct-horse";
      };
      users.users.bob.isNormalUser = true;
      services.getty.autologinUser = "alice";

      # A switch as schizo mode's is: a unit that changes a file.
      systemd.services."switch@" = {
        serviceConfig.Type = "oneshot";
        scriptArgs = "%i";
        script = "echo $1 > /run/switch";
      };

      # As vpn.nix has it, without sys-vpn behind the target.
      environment.systemPackages = [ pkgs.losos-vpn ];
      systemd.targets.losos-vpn.unitConfig.ConditionPathExists = "/var/lib/losos-vpn/tunnel.conf";
      losos.adminCalls.losos-vpn = {
        command = lib.getExe pkgs.losos-vpn;
        purpose = "change the VPN every connection goes through";
        path = [ pkgs.systemd ];
      };

      # There is no agent to answer for a command that is not on the
      # terminal, so polkit takes alice's word here.
      security.polkit.extraConfig = ''
        polkit.addRule(function (action, subject) {
          if (action.id === "org.losos.admin-call.losos-vpn" && subject.user === "alice") {
            return polkit.Result.YES;
          }
          return polkit.Result.NOT_HANDLED;
        });
      '';

      environment.etc."wg.conf".text = ''
        [Interface]
        PrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=
        Address = 10.64.0.2/32
        DNS = 10.64.0.1

        [Peer]
        PublicKey = xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=
        AllowedIPs = 0.0.0.0/0
        Endpoint = 192.0.2.1:51820
      '';
    };

  testScript = ''
    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds("pgrep -u alice -t tty1 bash")

    with subtest("systemctl refuses an administrator outright"):
        output = machine.fail("runuser -u alice -- systemctl start switch@on 2>&1")
        assert "Access denied" in output, output
        machine.fail("runuser -u alice -- systemd-run true")
        machine.fail("test -e /run/switch")

    with subtest("losos-system asks for the password and starts the unit"):
        machine.succeed("dmesg -n 1")
        machine.send_chars("clear; systemctl start switch@on\n")
        machine.wait_until_tty_matches("1", "Access denied")
        machine.send_chars("losos-system start switch@on\n")
        machine.wait_until_tty_matches("1", "Password:")
        machine.send_chars("correct-horse\n")
        machine.wait_until_succeeds("grep -qx on /run/switch")
        machine.screenshot("losos-system")

    with subtest("losos-vpn keeps the file it is handed, as root"):
        output = machine.succeed("runuser -u alice -- losos-vpn set mullvad 2>&1 < /etc/wg.conf")
        assert "Mullvad VPN through 192.0.2.1:51820" in output, output
        machine.succeed("grep -qx mullvad /var/lib/losos-vpn/provider")
        machine.succeed("test $(stat -c %U:%a /var/lib/losos-vpn/tunnel.conf) = root:600")
        machine.succeed("systemctl is-active losos-vpn.target")

    with subtest("a file the command refuses changes nothing and says why"):
        status, output = machine.execute("runuser -u alice -- losos-vpn set mullvad 2>&1 < /etc/hostname")
        assert status == 1 and "Mullvad VPN's file" in output, output
        machine.succeed("systemctl is-active losos-vpn.target")

    with subtest("only set and off run as root, whoever asks"):
        output = machine.fail("runuser -u alice -- losos-admin-call call losos-vpn up /etc/shadow 2>&1 < /dev/null")
        assert "runs set, off and nothing else" in output, output

    with subtest("someone polkit does not allow changes nothing"):
        output = machine.fail("runuser -u bob -- losos-vpn off 2>&1")
        assert "an administrator has to authenticate" in output, output
        machine.succeed("systemctl is-active losos-vpn.target")

    with subtest("losos-vpn off takes the file away"):
        machine.succeed("runuser -u alice -- losos-vpn off")
        machine.fail("test -e /var/lib/losos-vpn/tunnel.conf")
        machine.fail("systemctl is-active losos-vpn.target")

    with subtest("the journal says who asked, and never what they handed over"):
        journal = machine.succeed("journalctl -b --no-pager -o cat -u 'losos-admin-call-losos-vpn@*'")
        assert "running" in journal and "refused" in journal, journal
        assert "PrivateKey" not in journal and "yAnz5TF" not in journal, journal
  '';
}
