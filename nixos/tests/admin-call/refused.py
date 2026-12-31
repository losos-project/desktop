# What polkit refuses an administrator outright (admin-call.nix). `shell` is
# hers, on the first terminal.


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
        "org.freedesktop.udisks2.filesystem-fstab",
        "org.freedesktop.udisks2.filesystem-take-ownership",
        "org.freedesktop.udisks2.manage-swapspace",
        "org.freedesktop.udisks2.manage-md-raid",
        "org.freedesktop.udisks2.lvm2.manage-lvm",
        "org.freedesktop.udisks2.btrfs.manage-btrfs",
    ]
    refused += [f"org.freedesktop.home1.{a}" for a in ["create-home", "update-home", "manage-signing-keys"]]
    for prefix in ["machine1.", "import1.", "portable1.", "udisks2.filesystem-mount"]:
        own = [a for a in actions if a.startswith(f"org.freedesktop.{prefix}")]
        assert own, (prefix, actions)
        refused += own
    answers = {action: polkit(action) for action in refused}
    assert set(answers.values()) == {1}, answers
    for command, refusal in [("pkexec id", "Not authorized"), ("machinectl shell root@.host", "Access denied")]:
        output = machine.fail(f"runuser -u alice -- {command} 2>&1")
        assert refusal in output, output

with subtest("udisks mounts no drive on the host"):
    machine.succeed("truncate -s 16M /drive", "mkfs.ext4 -q /drive")
    drive = machine.succeed("losetup --find --show /drive").strip()
    machine.succeed("udevadm settle")
    machine.send_chars(f"clear; udisksctl mount --block-device {drive}\n")
    machine.wait_until_tty_matches("1", "Not authorized to perform operation")
    machine.fail(f"findmnt {drive}")
