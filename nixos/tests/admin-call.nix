# Administration without root (system-control.nix, admin-call.nix,
# docs/privileges.md), as someone at the machine meets it. alice is an
# administrator signed in on a terminal: systemctl refuses her,
# `losos-system` asks for her password and then starts the unit, and
# `losos-vpn`, which hands over a WireGuard file, changes the VPN through
# losos-admin-call once polkit allows it. bob, whom polkit does not allow,
# changes nothing. Neither pkexec nor systemd's and udisks' own services do
# root's work for alice, pkexec still runs GameMode's helpers (focus.nix), and
# removable drives still mount.
{ common }:

{ ... }:

{
  name = "losos-desktop-admin-call";

  # losos-admin-call, losos-focus and losos-vpn from the OS's overlay: the
  # derivations the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [
        common.nixosModules.system-control
        ../modules/system-control.nix
        ../modules/admin-call.nix
        ../modules/focus.nix
        ../modules/network.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      users.users.alice = {
        isNormalUser = true;
        extraGroups = [
          "wheel"
          "networkmanager"
        ];
        password = "correct-horse";
      };
      users.users.bob.isNormalUser = true;
      services.getty.autologinUser = "alice";
      # As desktop-services.nix has it, for removable drives.
      services.udisks2.enable = true;

      # A switch as schizo mode's is: a unit that changes a file.
      systemd.services."switch@" = {
        serviceConfig.Type = "oneshot";
        scriptArgs = "%i";
        script = "echo $1 > /run/switch";
      };

      # As vpn.nix has it, with a stand-in for sys-vpn and the hold.
      environment.systemPackages = [ pkgs.losos-vpn ];
      systemd.targets.losos-vpn.unitConfig.ConditionPathExists = "/var/lib/losos-vpn/tunnel.conf";
      systemd.services.losos-service-machine-sys-vpn = {
        aliases = [ "losos-vpn-hold.service" ];
        partOf = [ "losos-vpn.target" ];
        wantedBy = [ "losos-vpn.target" ];
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
        };
        script = "true";
      };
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

  testScript = { nodes, ... }: ''
    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds("pgrep -u alice -t tty1 bash")

    with subtest("systemctl refuses an administrator outright"):
        output = machine.fail("runuser -u alice -- systemctl start switch@on 2>&1")
        assert "Access denied" in output, output
        machine.fail("runuser -u alice -- systemd-run true")
        machine.fail("test -e /run/switch")

    shell = machine.succeed("pgrep -u alice -t tty1 bash").split()[0]

    # 0 is allowed, 1 refused, and 2 would ask for a password and then allow it.
    def polkit(action):
        return machine.execute(f"pkcheck --action-id {action} --process {shell}")[0]

    with subtest("nothing that would be root's work for a password is even asked about"):
        actions = machine.succeed("pkaction").split()
        refused = [
            "org.freedesktop.policykit.exec",
            "org.freedesktop.systemd1.reply-password",
            "io.systemd.sysext.manage",
            "io.systemd.confext.manage",
            "org.freedesktop.udisks2.modify-system-configuration",
            "org.freedesktop.udisks2.read-system-configuration-secrets",
            "org.freedesktop.udisks2.open-device-system",
            "org.freedesktop.udisks2.modify-device-system",
            "org.freedesktop.udisks2.filesystem-take-ownership",
            "org.freedesktop.udisks2.manage-swapspace",
            "org.freedesktop.udisks2.manage-md-raid",
            "org.freedesktop.udisks2.lvm2.manage-lvm",
            "org.freedesktop.udisks2.btrfs.manage-btrfs",
        ]
        refused += [f"org.freedesktop.home1.{a}" for a in ["create-home", "update-home", "manage-signing-keys"]]
        for service in ["machine1", "import1", "portable1"]:
            own = [a for a in actions if a.startswith(f"org.freedesktop.{service}.")]
            assert own, (service, actions)
            refused += own
        answers = {action: polkit(action) for action in refused}
        assert set(answers.values()) == {1}, answers
        for command, refusal in [("pkexec id", "Not authorized"), ("machinectl shell root@.host", "Access denied")]:
            output = machine.fail(f"runuser -u alice -- {command} 2>&1")
            assert refusal in output, output

    with subtest("a removable drive still mounts, and people change their own account, without asking"):
        assert polkit("org.freedesktop.udisks2.filesystem-mount") == 0
        assert polkit("org.freedesktop.home1.update-home-by-owner") == 0

    with subtest("networkmanager's members change networks, not the computer's name or DNS"):
        for action in ["network-control", "settings.modify.system"]:
            assert polkit(f"org.freedesktop.NetworkManager.{action}") == 0, action
        for action in ["settings.modify.hostname", "settings.modify.global-dns", "reload", "checkpoint-rollback"]:
            assert polkit(f"org.freedesktop.NetworkManager.{action}") == 2, action

    with subtest("pkexec runs GameMode's helper as root"):
        mitigate = "/proc/sys/kernel/split_lock_mitigate"
        after = "0" if machine.succeed(f"cat {mitigate}").strip() == "1" else "1"
        helper = "${nodes.machine.programs.gamemode.package}/libexec/procsysctl"
        machine.send_chars(f"clear; pkexec {helper} split_lock_mitigate {after}\n")
        machine.wait_until_succeeds(f"grep -qx {after} {mitigate}")

    with subtest("losos-system asks for the password and starts the unit"):
        machine.succeed("dmesg -n 1")
        machine.send_chars("clear; systemctl start switch@on\n")
        machine.wait_until_tty_matches("1", "Access denied")
        machine.send_chars("losos-system start switch@on\n")
        machine.wait_until_tty_matches("1", r"Authenticating as: alice\s+Password:")
        machine.send_chars("correct-horse\n")
        machine.wait_until_succeeds("grep -qx on /run/switch")
        machine.screenshot("losos-system")

    with subtest("losos-vpn keeps the file it is handed, as root"):
        output = machine.succeed("runuser -u alice -- losos-vpn set mullvad 2>&1 < /etc/wg.conf")
        assert "Mullvad VPN through 192.0.2.1:51820" in output, output
        machine.succeed("grep -qx mullvad /var/lib/losos-vpn/provider")
        machine.succeed("test $(stat -c %U:%a /var/lib/losos-vpn/tunnel.conf) = root:600")
        machine.succeed("systemctl is-active losos-vpn.target")
        # Anyone is told which VPN is set, and nobody else sees the file.
        assert "vpn=mullvad" in machine.succeed("runuser -u bob -- losos-vpn")
        machine.fail("runuser -u bob -- cat /var/lib/losos-vpn/tunnel.conf")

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
        machine.fail("test -e /var/lib/losos-vpn/tunnel.conf", "systemctl is-active losos-vpn.target")

    with subtest("the journal says who asked, and never what they handed over"):
        journal = machine.succeed("journalctl -b --no-pager -o cat -u 'losos-admin-call-losos-vpn@*'")
        assert "running" in journal and "refused" in journal, journal
        assert "PrivateKey" not in journal and "yAnz5TF" not in journal, journal
  '';
}
