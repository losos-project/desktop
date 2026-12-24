# What installer-boot.nix's BIOS half does differently: it installs onto three
# disks and reads back the /home across them (docs/installer.md, "Installing
# onto several disks").
{
  # The install request's other disks, and their sizes in MiB: any will do.
  more = [
    "/dev/vdc"
    "/dev/vdd"
  ];
  sizes = [
    2048
    4096
  ];

  testScript = ''
    # No UEFI, so no PIN at startup is offered.
    machine.fail("grep -q '\"encryption\":true' /tmp/install.log")

    with subtest("/home is one filesystem over the three disks"):
        home = machine.succeed(
            "lsblk --raw --noheadings --output PATH,PARTTYPENAME /dev/vdb"
            " | awk '/Linux.*home/ { print $1 }'"
        ).strip()
        machine.succeed(f"mkdir -p /mnt/home && mount {home} /mnt/home")
        devices = machine.succeed("ls /sys/fs/btrfs/*/devices").split()
        assert {"vdc1", "vdd1"} < set(devices) and len(devices) == 3, devices
        machine.succeed("umount /mnt/home")
        # Root is made too, and plain: no PIN was asked for.
        machine.succeed("blkid -t LABEL=root-x86-64 -o value -s TYPE /dev/vdb* | grep -qx ext4")
  '';
}
