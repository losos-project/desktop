# /home over two disks through a factory reset (modules/home-disks.nix): the
# image boots on one disk, a second is tied to it as the installer ties one,
# and the reset has to make /home again on both. installer-boot.nix's BIOS
# half checks the installer's part.
{ self }:

{ lib, ... }:

let
  image = import ./image.nix { inherit self; };
in
{
  name = "losos-desktop-home-disks";

  # The module adds its own overlay, which the test framework's shared,
  # read-only package set would refuse.
  node.pkgsReadOnly = false;

  # Beside the shared node, so the system is boot.nix's to the byte and the
  # tests share one disk image.
  nodes.machine = lib.mkMerge [
    image.node
    {
      virtualisation.emptyDiskImages = [
        8192
        1024
      ];
    }
  ];

  testScript =
    { nodes, ... }:
    image.disk nodes.machine
    + ''
      def devices():
          return machine.succeed("ls /sys/fs/btrfs/*/devices").split()

      def partition(column, kind):
          return machine.succeed(
              f"lsblk --raw --noheadings --output {column},PARTTYPE /dev/vda"
              f" | awk '$2 == \"{kind}\" {{ print $1 }}'"
          ).strip()

      def claim(disk):
          esp = partition("PARTUUID", "c12a7328-f81f-11d2-ba4b-00a0c93ec93b")
          machine.succeed(
              f"printf 'label: gpt\\nname=losos-home-{esp[:23]}\\n' | sfdisk --quiet {disk}"
          )

      machine.wait_for_unit("multi-user.target")

      with subtest("one disk is one ext4 /home, and nothing is left to do"):
          machine.succeed("findmnt --kernel --types ext4 /home")
          machine.succeed("systemctl is-active losos-home-disks.service")

      with subtest("a factory reset puts /home on both disks"):
          # As the installer leaves them: the disk labelled after the ESP, and
          # /home after how many there are.
          claim("/dev/vdb")
          home = partition("PARTN", "933ac7e1-2eb4-4f13-b844-0e14e2aef915")
          machine.succeed(
              f"sfdisk --no-tell-kernel --part-label /dev/vda {home} losos-home+1"
          )
          machine.succeed("touch /home/before")
          machine.succeed("systemctl start --no-block factory-reset.target")
          machine.wait_for_shutdown()
          machine.start()
          machine.wait_for_unit("multi-user.target")
          machine.succeed("findmnt --kernel --types btrfs /home")
          machine.fail("test -e /home/before")
          assert "vdb1" in devices(), devices()
          # Asked for at this boot, and skipped: a unit nobody started reads
          # "no" as well, with a time of 0.
          growing = machine.succeed(
              "systemctl show --property ConditionResult,ConditionTimestampMonotonic"
              " systemd-growfs@home.service"
          ).split()
          assert "ConditionResult=no" in growing, growing
          assert "ConditionTimestampMonotonic=0" not in growing, growing
          machine.succeed("touch /home/after")

      with subtest("the next boot waits for both, and adds no disk it was not made for"):
          claim("/dev/vdc")
          machine.shutdown()
          machine.start()
          machine.wait_for_unit("multi-user.target")
          machine.succeed("test -e /home/after")
          assert len(devices()) == 2, devices()
          machine.fail("journalctl --boot --unit losos-home-disks.service | grep -q 'btrfs device'")

      with subtest("a person's encrypted home works on it"):
          # As in boot.nix: homectl may give up before homed is done.
          machine.execute(
              "NEWPASSWORD=correct-horse homectl create alice --storage=luks "
              "--disk-size=256M --member-of=wheel --enforce-password-policy=no"
          )
          machine.wait_until_succeeds("homectl inspect alice | grep -q 'State: inactive'")
          machine.execute("PASSWORD=correct-horse homectl activate alice")
          machine.wait_until_succeeds("homectl inspect alice | grep -q 'State: active'")
          machine.succeed("touch /home/alice/file && homectl deactivate alice")
    '';
}
