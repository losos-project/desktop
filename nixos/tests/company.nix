# Company accounts (company.nix, docs/company.md).
#
# `box` is a LosOS box as far as the bridge can tell: Authelia, which is
# what LosOS Login is, under /auth/ behind one nginx with a self-signed
# certificate for testbox.local, made and stated under /setup/ the way the
# box does it (modules/tls.nix in the LosOS repository), and a `GET
# /api/edge` behind Authelia that names a gateway of the secondary cluster
# `office`, as lososd says when the box goes through one. `desktop` has
# homed, the bridge and the console's PAM stack. It is joined to the box,
# then people log in through PAM: the first login makes each a homed record
# in the realm `office`, an administrator of the box becomes one here, a
# wrong password and a person disabled at the box are refused, the box out
# of reach falls back to homed for those who logged in before and to
# nobody else, and a password changed at the box re-keys the home. Between
# logins the box's people list locks those it removed, and the company's
# Mesh CI jobs (a stand-in for the box's, as lososd relays them) run their
# fixed steps here and refuse anything else.
#
# Not the whole image, only what the bridge needs, so it boots the test
# driver's kernel quickly and runs without KVM too.
{ lib, ... }:

let
  boxName = "testbox.local";
  adaPassword = "Ada-test-password-1";
  bobPassword = "bob12"; # too weak for this PC, not for the company
  bobNewPassword = "Bob-test-password-2";
  carolPassword = "Carol-test-password-1";

  # The token lososd's `POST /api/devices/directory` gives the joined
  # computer.
  directoryToken = "losos_dir_0123abcd_${lib.fixedWidthString 40 "0" "f"}";
in
{
  name = "losos-desktop-company";

  # The desktop's packages come from the OS's overlay; the box's are
  # nixpkgs' own.
  node.pkgsReadOnly = false;

  nodes.box = import ./company/box.nix {
    inherit
      boxName
      adaPassword
      bobPassword
      bobNewPassword
      carolPassword
      directoryToken
      ;
  };

  nodes.desktop =
    { nodes, pkgs, ... }:
    {
      imports = [
        ../modules/accounts.nix
        ../modules/company.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      security.polkit.enable = true;
      environment.systemPackages = [
        pkgs.curl
        pkgs.openssl
        pkgs.pamtester
      ];
      networking.hosts.${nodes.box.networking.primaryIPAddress} = [ boxName ];
      # Someone who may not join the computer: a plain account, no polkit
      # agent to ask an administrator.
      users.users.eve = {
        isNormalUser = true;
        uid = 1500;
      };
      # Plain directories in place of the image's LUKS homes: formatting a
      # LUKS volume takes a guest without KVM longer than homectl waits.
      # The password is the record's either way, so the bridge cannot tell.
      services.homed.settings.Home.DefaultStorage = lib.mkForce "directory";
      # The people list goes out of step only when a subtest says so, so
      # the sync runs when that subtest starts it, not on its timer.
      systemd.timers.losos-login-bridge-sync.wantedBy = lib.mkForce [ ];
      virtualisation.diskSize = 6144;
      virtualisation.memorySize = 2048;
    };

  testScript = lib.concatStringsSep "\n" [
    ''
      import json
      import shlex

      def pam(user, *answers):
          """Authenticates through the console's `login` stack, as the
          console and derisk's own stack do, and returns (ok, output)."""
          stdin = "".join(a + "\n" for a in answers)
          status, out = desktop.execute(
              f"printf %s {shlex.quote(stdin)} | pamtester login {user} authenticate 2>&1"
          )
          return status == 0, out

      def record(user):
          return json.loads(desktop.succeed(f"userdbctl user {user} --json=short"))

      def box_people(version):
          # Moved in: Authelia watches, and can read a copy before its mode lets it.
          box.succeed(f"cd /var/lib/losos-identity && install -m 0644 /etc/people/{version}.yml new && mv new users.yml")
          box.sleep(3)

      # One after the other: two machines booting at once without KVM can
      # take longer than the driver waits for a machine's shell.
      box.start()
      box.wait_for_unit("nginx.service")
      box.wait_for_unit("authelia-losos.service")
      box.wait_until_succeeds("curl -skf https://${boxName}/auth/api/health")
      desktop.start()
      desktop.wait_for_unit("multi-user.target")
      desktop.wait_for_unit("systemd-homed.service")
      desktop.wait_for_unit("losos-login-bridge.socket")
    ''
    (import ./company/joining.nix {
      inherit
        boxName
        adaPassword
        bobPassword
        directoryToken
        ;
    })
    (import ./company/logins.nix {
      inherit
        adaPassword
        bobPassword
        bobNewPassword
        carolPassword
        ;
    })
    (import ./company/ci-jobs.nix)
    ''
      with subtest("local accounts are not the bridge's"):
          box.block()
          ok, out = pam("local", "Local-test-password-1")
          assert ok, out
          box.unblock()

      with subtest("leaving the company keeps the accounts, logged in by homed"):
          desktop.succeed("losos-login-bridge leave")
          desktop.fail("test -e /var/lib/losos-login-bridge/directory-token")
          ok, out = pam("ada", "${adaPassword}")
          assert ok, out
          ok, out = pam("carol", "${carolPassword}")
          assert not ok, out
    ''
  ];
}
