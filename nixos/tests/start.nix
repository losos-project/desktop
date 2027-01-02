# The image starts, twice: to the first-boot setup, and once there is a user to
# its login screen, then with /bin as an update from an older version leaves
# it. Under UEFI, or with `bios` on a legacy BIOS. CI publishes no release this
# fails on (ci.yml's `start`), so it checks nothing else: a fault in one
# feature is no reason to hold every release back, and boot.nix and
# boot-bios.nix look for those.
{
  self,
  bios ? false,
}:

{ lib, ... }:

let
  image = import ./image.nix { inherit self; };
in
{
  name = "losos-desktop-start${lib.optionalString bios "-bios"}";

  # The module adds its own overlay, which the test framework's shared,
  # read-only package set would refuse.
  node.pkgsReadOnly = false;

  # The shared node, with what it changes about a first start put back to what
  # a release does: the setup asks for a user, and the initrd's repart finds
  # the disk by itself. `start` and `start-bios` share this image.
  nodes.machine = lib.mkMerge [
    image.node
    {
      virtualisation.useEFIBoot = !bios;
      services.homed.promptOnFirstBoot = lib.mkOverride 40 true;
      systemd.services.derisk-setup.enable = lib.mkForce true;
      boot.initrd.systemd.repart.device = lib.mkForce null;
      boot.initrd.systemd.services.systemd-repart.after = lib.mkOverride 40 [ ];
    }
  ];

  testScript =
    { nodes, ... }:
    image.disk nodes.machine
    + ''

      def stays(process):
          # What draws a screen is started again, or replaced by the console's
          # wizard, when it dies. So the same one has to be there for a while.
          # It is derisk-gpui, which derisk starts once it has the display:
          # derisk alone can wait for a card, or stay with nothing to show.
          machine.wait_until_succeeds(process, timeout=300)
          first = machine.succeed(process)
          machine.sleep(20)
          assert machine.succeed(process) == first, f"not the same process: {process}"

      with subtest("The first start lays out the disk and shows the setup"):
          # graphical.target waits for the setup, so it is not there yet. The
          # brackets keep pgrep from finding the shell that runs it.
          stays("pgrep --oldest --uid root --full '[d]erisk-gpui setup'")
          machine.${if bios then "fail" else "succeed"}("test -d /sys/firmware/efi")

      with subtest("With a user, the next start shows the login screen"):
          # A directory, as an encrypted home can take a busy runner longer
          # than the two minutes homectl waits. boot.nix makes one of those.
          machine.succeed(
              "NEWPASSWORD=correct-horse homectl create alice --storage=directory "
              "--member-of=wheel --enforce-password-policy=no"
          )
          # What bin-sh.nix is for. An older version's shell is gone by now.
          machine.succeed(
              "rm /bin; mkdir /bin; ln -s /nix/store/gone/bin/sh /bin/sh; ! test -e /bin/sh"
          )
          machine.shutdown()
          machine.start()
          machine.wait_for_unit("graphical.target")
          machine.wait_for_unit("display-manager.service")
          stays("pgrep --oldest --uid derisk-greeter --full 'derisk-gpui greeter'")
          # The same, by what decides whether an update is marked good. It
          # passes a PC that never showed one too, so look for the record:
          # without it a derisk that stopped saying what is on the screen
          # would cost every PC its next update.
          machine.wait_for_unit("losos-login-health.service")
          machine.succeed("test -s /run/derisk-dm/on-screen")
          machine.succeed("test -e /var/lib/losos-login-health/shown")
          machine.succeed("test ! -L /bin && /bin/sh -c true")
    '';
}
