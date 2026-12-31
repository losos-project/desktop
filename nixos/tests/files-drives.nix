# The PC's own drives in Files (../modules/files-drives.nix,
# docs/files-machine.md): a second internal disk with a partition as Windows
# makes it and one of Linux's, and an SD card in a reader that the PC keeps
# because it has no IOMMU. The card opens by itself. The disk's partitions
# are offered, opened for an administrator only, written to, ejected, opened
# again, and closed once the person who opened them has left the screen. Two
# more are encrypted and open with their password, and a person opens the
# image of a disc (files-drives/). The host's kernel mounts none of them.
#
# Only the host's modules, not the whole image, and the files machine runs
# under emulation, as in service-machines.nix.
{ common }:

{ ... }:

{
  name = "losos-desktop-files-drives";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      card =
        pkgs.runCommand "card.img"
          {
            nativeBuildInputs = [
              pkgs.dosfstools
              pkgs.mtools
            ];
          }
          ''
            truncate -s 64M card
            mkfs.vfat -n CARD card
            echo "from the camera" > photo
            mcopy -i card photo ::photo
            mv card $out
          '';
      samples = pkgs.callPackage ./files-drives/samples.nix { };
    in
    {
      imports = [
        common.nixosModules.system-control
        ./emulated-guests.nix
        ../modules/system-control.nix
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/hypervisor.nix
        ../modules/service-machines.nix
        ../modules/busybox-guests.nix
        ../modules/busybox-host-kernel.nix
        ../modules/passthrough.nix
        ../modules/vm-call.nix
        ../modules/network-machine.nix
        ../modules/files-machine.nix
      ];
      # The OS's overlay without its patched GTK and Qt, which nothing here
      # draws with (service-machines.nix does the same).
      nixpkgs.overlays = [
        (
          final: prev:
          removeAttrs (import ../pkgs final prev) [
            "gtk3"
            "gtk4"
            "qt5"
            "qt6"
          ]
        )
      ];
      losos.machines.network.enable = false;
      losos.machines.files.enable = true;

      virtualisation = {
        cores = 4;
        memorySize = 4096;
        emptyDiskImages = [ 512 ];
        qemu.options = [
          "-device sdhci-pci"
          "-drive if=none,id=card,format=raw,snapshot=on,file=${card}"
          "-device sd-card,drive=card"
        ];
      };

      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
      };
      users.users.bob.isNormalUser = true;
      services.getty.autologinUser = "alice";
      # No agent is there to ask alice for her password (admin-call.nix has
      # that half), so polkit takes her word, and hers alone.
      security.polkit.extraConfig = lib.mkBefore ''
        polkit.addRule(function (action, subject) {
          if (action.id === "org.losos1.system.manage-units" && subject.user === "alice") {
            return polkit.Result.YES;
          }
          return polkit.Result.NOT_HANDLED;
        });
      '';

      environment.systemPackages = [
        pkgs.cryptsetup
        pkgs.ntfs3g
      ];
      environment.etc.samples.source = samples;
    };

  testScript = ''
    start_all()
    machine.wait_for_unit("getty@tty1.service")
    machine.wait_until_succeeds("loginctl show-seat seat0 -p ActiveSession --value | grep -q .")

    def drives():
        lines = machine.succeed("su alice -c 'losos-files drives'").splitlines()
        return [line.split("\t")[:3] for line in lines]

    def closed(*devices):
        for device in devices:
            machine.wait_until_succeeds(
                f"systemctl show -P ActiveState losos-files-drive@{device} | grep -qx inactive", timeout=120
            )

    with subtest("an SD card opens by itself"):
        machine.wait_until_succeeds("mountpoint -q /run/media/alice/CARD", timeout=900)
        machine.succeed("su alice -c 'cat /run/media/alice/CARD/photo' | grep -qx 'from the camera'")
        machine.succeed("su alice -c 'losos-files eject CARD'")
        machine.wait_until_fails("mountpoint -q /run/media/alice/CARD", timeout=60)

    with subtest("the second disk's partitions are offered"):
        machine.succeed(
            "sfdisk /dev/vdb < /etc/samples/partitions",
            "udevadm settle",
            "mkntfs -Q -L Windows /dev/vdb1",
            "mkfs.ext4 -q -L Archive /dev/vdb2",
            "udevadm trigger --settle /dev/vdb1 /dev/vdb2",
        )
        offered = [drive for drive in drives() if drive[0].startswith("vdb")]
        assert offered == [["vdb1", "Windows", "ntfs"], ["vdb2", "Archive", "ext4"]], offered

    with subtest("only an administrator opens one, and only what is offered"):
        machine.fail("su bob -c 'losos-files open vdb2'")
        machine.fail("su alice -c 'losos-files open vda'")
        machine.fail("su alice -c 'losos-files open ../vdb1'")
        machine.fail("mountpoint -q /run/media/alice/Archive")

    with subtest("one that cannot be read leaves the machine and is offered again"):
        # Its table of block groups, without which nothing mounts it.
        table = "dd bs=1k count=4 conv=notrunc,fsync"
        machine.succeed(
            f"{table} if=/dev/vdb2 skip=2 of=/tmp/table",
            f"{table} if=/dev/zero of=/dev/vdb2 seek=2",
        )
        said = machine.fail("su alice -c 'losos-files open vdb2' 2>&1")
        assert "Archive cannot be read" in said, said
        machine.fail("test -e /run/losos-files-drives/vdb2")
        assert "vdb2" in [drive[0] for drive in drives()]
        machine.succeed(f"{table} if=/tmp/table of=/dev/vdb2 seek=2")

    with subtest("both open in the files machine, and not on the host"):
        for name, device in (("Windows", "vdb1"), ("Archive", "vdb2")):
            folder = machine.succeed(f"su alice -c 'losos-files open {device}'").strip()
            assert folder == f"/run/media/alice/{name}", folder
        assert not [drive for drive in drives() if drive[0] in ("vdb1", "vdb2")]
        machine.fail("grep '^/dev/vdb' /proc/self/mounts")
        machine.fail("mount /dev/vdb2 /mnt")
        machine.succeed(
            "su alice -c 'head -c 8M /dev/urandom > /run/media/alice/Windows/f'",
            "su alice -c 'cp /run/media/alice/Windows/f /tmp/f'",
        )
        machine.fail("su bob -c 'ls /run/media/alice/Windows'")

    with subtest("an ejected drive has everything on it and opens again"):
        machine.succeed("su alice -c 'losos-files eject Windows'")
        closed("vdb1")
        machine.succeed("ntfscat /dev/vdb1 f | cmp - /tmp/f")
        assert "vdb1" in [drive[0] for drive in drives()]
        machine.succeed("su alice -c 'losos-files open vdb1'")
        machine.succeed("cmp /run/media/alice/Windows/f /tmp/f")

    ${builtins.readFile ./files-drives/locked.py}
    with subtest("all are closed when the person who opened them leaves"):
        machine.succeed("systemctl stop getty@tty1.service", "loginctl terminate-user alice || true")
        closed("vdb1", "vdb2", "vdb3")
        machine.succeed("fsck.ext4 -fn /dev/vdb2", "ntfscat /dev/vdb1 f | cmp - /tmp/f")
        machine.succeed(
            "echo -n secret | cryptsetup open --key-file - /dev/vdb3 inside",
            "debugfs -R 'cat day' /dev/mapper/inside | grep -qx dear",
        )
  '';
}
