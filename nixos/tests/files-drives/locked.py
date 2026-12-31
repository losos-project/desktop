# What needs a password, and discs that are files (../files-drives.nix).
def unlock(device, password, who="alice"):
    return f"su {who} -c 'echo {password} | losos-files open {device} 2>&1'"

with subtest("encrypted partitions are offered"):
    machine.succeed(
        "echo -n secret | cryptsetup luksFormat --batch-mode --key-file - /dev/vdb3",
        "echo -n secret | cryptsetup open --key-file - /dev/vdb3 inside",
        "mkfs.ext4 -q -L Diary /dev/mapper/inside",
        "cryptsetup close inside",
        "dd if=/etc/samples/bitlocker of=/dev/vdb4 bs=1M conv=fsync",
        "udevadm trigger --settle /dev/vdb3 /dev/vdb4",
    )
    offered = {drive[0]: drive[2] for drive in drives()}
    assert offered["vdb3"] == "crypto_LUKS" and offered["vdb4"] == "BitLocker", offered

with subtest("one opens for an administrator with its password"):
    machine.fail(unlock("vdb3", "secret", who="bob"))
    machine.fail("test -e /run/losos-files-drives/vdb3")
    said = machine.fail(unlock("vdb3", "guess"))
    assert "The password is wrong" in said, said
    # It is in the files machine, waits for another try, and is still offered.
    assert "vdb3" in [drive[0] for drive in drives()]
    folder = machine.succeed(unlock("vdb3", "secret")).strip()
    assert folder == "/run/media/alice/Diary", folder
    assert "vdb3" not in [drive[0] for drive in drives()]
    machine.succeed("su alice -c 'echo dear > /run/media/alice/Diary/day'")
    machine.fail("ls /dev/mapper/* | grep -v control")

with subtest("BitLocker's opens too, and is locked again once it is ejected"):
    folder = machine.succeed(unlock("vdb4", "anaconda")).strip()
    name = folder.removeprefix("/run/media/alice/")
    machine.succeed(f"mountpoint -q {folder}", f"su alice -c 'losos-files eject {name}'")
    closed("vdb4")
    assert "vdb4" in [drive[0] for drive in drives()]

with subtest("a person opens the image of a disc that is theirs to read"):
    machine.succeed("install -o alice -m 0600 /etc/samples/trip.iso /home/alice/trip.iso")
    folder = machine.succeed("su alice -c 'losos-files open /home/alice/trip.iso'").strip()
    assert folder == "/run/media/alice/TRIP", folder
    machine.succeed(f"su alice -c 'cat {folder}/photo' | grep -qx 'from the trip'")
    machine.fail("losetup --list --noheadings | grep .")
    said = machine.fail("su bob -c 'losos-files open /etc/samples/trip.iso' 2>&1")
    assert "only who is at the screen" in said, said
    machine.fail("su alice -c 'losos-files open /etc/samples/partitions'")
    machine.succeed("su alice -c 'losos-files eject TRIP'")
    machine.wait_until_fails("systemctl list-units --plain | grep losos-files-disc@", timeout=60)

