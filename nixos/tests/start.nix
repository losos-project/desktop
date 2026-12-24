# The image starts, twice, and shows its login screen: under UEFI, or with
# `bios` on a legacy BIOS. CI publishes no release this fails on (ci.yml's
# `start`), so it checks nothing else: a fault in one feature is no reason to
# hold every release back, and boot.nix and boot-bios.nix look for those.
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

  # Beside the shared node, as in boot-bios.nix, so every boot test starts
  # the same disk image.
  nodes.machine = lib.mkMerge [
    image.node
    { virtualisation.useEFIBoot = !bios; }
  ];

  testScript =
    { nodes, ... }:
    image.disk nodes.machine
    + ''

      def login_screen():
          machine.wait_for_unit("graphical.target")
          machine.wait_for_unit("display-manager.service")
          # The display manager is up before the login screen it runs, and
          # starts another when that one dies. So the same one has to be
          # there for a while.
          greeter = "pgrep --oldest --uid derisk-greeter --full 'derisk.* greeter'"
          machine.wait_until_succeeds(greeter, timeout=300)
          first = machine.succeed(greeter)
          machine.sleep(20)
          assert machine.succeed(greeter) == first, "the login screen started again"

      with subtest("The first start lays out the disk and shows the login screen"):
          login_screen()
          machine.${if bios then "fail" else "succeed"}("test -d /sys/firmware/efi")

      with subtest("The next start shows it too"):
          machine.shutdown()
          machine.start()
          login_screen()
    '';
}
