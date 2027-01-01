# losos-account (accounts.nix, docs/users.md), run through losos-admin-call:
# alice, an administrator, adds someone from a name, a password and a role,
# renames them and changes their role, and homed keeps the account. bob, whom
# polkit does not allow, adds nobody. And an account is found while many
# programs wait for a name server that does not answer.
{
  name = "losos-desktop-accounts";

  # losos-account from the OS's overlay: the derivation the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [ ../modules/accounts.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      # A name server that takes every question and answers none.
      systemd.services.silent-dns.script = ''
        printf 'nameserver 127.0.0.9\noptions timeout:30\n' > /run/silent.conf
        ${lib.getExe' pkgs.util-linux "mount"} --bind /run/silent.conf "$(realpath /etc/resolv.conf)"
        exec ${lib.getExe pkgs.socat} -u UDP4-RECV:53,bind=127.0.0.9 OPEN:/dev/null
      '';

      # A LUKS home takes a guest without KVM longer than homectl waits.
      services.homed.settings.Home.DefaultStorage = lib.mkForce "directory";
      # NetworkManager's, which every account here is in (network.nix).
      users.groups.networkmanager = { };

      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
      };
      users.users.bob.isNormalUser = true;
      # No agent is there to ask alice for her password (admin-call.nix has
      # that half), so polkit takes her word.
      security.polkit.extraConfig = ''
        polkit.addRule(function (action, subject) {
          if (action.id === "org.losos.admin-call.losos-account" && subject.user === "alice") {
            return polkit.Result.YES;
          }
          return polkit.Result.NOT_HANDLED;
        });
      '';
    };

  testScript = ''
    password = "correct-horse-battery"

    def account(change, typed="", who="alice"):
        return f"printf '{typed}' | runuser -u {who} -- losos-admin-call call losos-account {change} 2>&1"

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("systemd-homed.service")

    with subtest("someone polkit does not allow adds nobody"):
        output = machine.fail(account("create carol standard", f"Carol\\n{password}\\n", who="bob"))
        assert "an administrator has to authenticate" in output, output

    with subtest("a password homed refuses is its reason, and not a wait"):
        output = machine.fail(account("create carol standard", "Carol\\n123\\n"))
        assert "too weak" in output, output

    with subtest("an administrator adds someone from a name, a password and a role alone"):
        machine.fail(account("create carol disk", f"Carol\\n{password}\\n"))
        machine.fail("id carol")
        output = machine.fail(account("create systemd-homed standard", f"Carol\\n{password}\\n"))
        assert "belongs to the system" in output, output
        machine.succeed(account("create carol standard", f"Carol\\n{password}\\n"))
        assert machine.succeed("id -nG carol").split() == ["carol", "networkmanager"]

    with subtest("renames them and makes them an administrator, and takes that back"):
        machine.succeed(account("rename carol", "Carol King\\n"))
        machine.succeed("getent passwd carol | grep 'Carol King'")
        machine.succeed(account("administrator carol"))
        assert "wheel" in machine.succeed("id -nG carol").split()
        machine.succeed(account("standard carol"))
        assert "wheel" not in machine.succeed("id -nG carol").split()

    with subtest("people are found while names of computers are not"):
        machine.succeed("systemctl start silent-dns.service")
        machine.wait_until_succeeds("ss -lun | grep -q 127.0.0.9:53")
        for n in range(20):
            machine.succeed(f"systemd-run --quiet getent ahosts host{n}.example.org")
        # nsncd stops once it has had no worker to spare for 10 seconds.
        machine.sleep(15)
        machine.wait_until_succeeds("getent passwd carol", timeout=20)
        journal = machine.succeed("journalctl -b --no-pager -o cat -u nscd")
        assert "timed out waiting for an available worker" not in journal, journal

    with subtest("the journal says who asked, and never the password"):
        journal = machine.succeed("journalctl -b --no-pager -o cat -u 'losos-admin-call-losos-account@*'")
        assert "running" in journal and "refused" in journal, journal
        assert password not in journal, journal
  '';
}
