# Administration without root: `losos-system`, from losos-project/common.
#
# An administrator changes the system with `losos-system`, which asks a
# daemon that runs as an account of its own. The daemon asks polkit whether
# the caller may, and an administrator authenticates as themselves before it
# starts, stops, restarts or reloads a unit or updates the system. That is
# all it does: it runs no command as root, which is why sudo, su and run0
# are gone and not replaced (accounts.nix). docs/system-control.md has the
# commands. The module itself is common's `system-control`, imported by
# flake.nix; this is the setting this OS gives it.
{ ... }:

{
  losos.common.systemControl = {
    enable = true;
    # The only way in. Without it an administrator could still drive
    # systemd directly, and run0 or `systemd-run` would hand them root past
    # the service; with it `systemctl restart` and run0 are refused. Root is
    # never asked: systemd lets it through without polkit. A narrower rule
    # before it (disk.nix lets an administrator ask for a factory reset)
    # still answers first.
    exclusive = true;
    # What an update is here: systemd-sysupdate installs the next image into
    # the slot not booted, and the second unit reboots into it.
    update = {
      install = "systemd-sysupdate-update.service";
      reboot = "systemd-sysupdate-reboot.service";
    };
    # Root shells, and the factory reset, which has a rule of its own that
    # asks every time (disk.nix).
    neverStart = [
      "debug-shell.service"
      "emergency.service"
      "emergency.target"
      "rescue.service"
      "rescue.target"
      "factory-reset.target"
      "systemd-factory-reset-request.service"
    ];
    # What keeps connections inside schizo mode and the VPN. `losos-schizo
    # off` and `losos-vpn off` are the way to turn those off, and they stop
    # these as root. losos-schizo-identity is only there without a network
    # machine.
    neverStop = [
      "losos-net-schizo.service"
      "losos-schizo.target"
      "losos-schizo-hold.service"
      "losos-schizo-identity.service"
      "losos-schizo-kill-switch.service"
      "losos-schizo-network.service"
      "losos-schizo-reboot.timer"
      "losos-vpn.target"
      "losos-vpn-hold.service"
    ];
  };

  # Homed administrators are not in /etc/group. NixOS's unix-group:wheel
  # then names nobody, and polkit's dialog asks for root, who has no
  # password. This rule names the caller when they are in wheel. polkit takes
  # the first rule that answers, an empty list too, so this one has a file
  # that is read before NixOS's 10-nixos.rules.
  environment.etc."polkit-1/rules.d/05-losos-administrators.rules".text = ''
    polkit.addAdminRule(function (action, subject) {
      return subject.isInGroup("wheel") ? ["unix-user:" + subject.user] : null;
    });
  '';

  # Other services would run an administrator's own code as root, or write
  # root's files, for the same password, so polkit refuses them too. Root is
  # never asked, so sysupdate still installs updates.
  #
  # - pkexec, which is in the image for GameMode's helpers (focus.nix). They
  #   have polkit actions of their own, so refusing pkexec's general one
  #   leaves them alone. reply-password is the one other program in the image
  #   with such an action, systemd's, which nothing here runs.
  # - machined, importd and portabled, which run code and write files as
  #   root. All of their actions, by prefix, so that one a newer systemd
  #   adds is refused as well.
  # - sysext and confext, which merge what is in /var/lib/extensions and
  #   /var/lib/confexts into /usr and /etc.
  # - udisks, where it writes fstab, opens or formats the system's own
  #   disks, turns on swap, builds RAID, LVM or btrfs volumes, or makes
  #   someone the owner of all of a drive's files.
  # - udisks, where it mounts anything. A drive's filesystem is for the files
  #   machine to read, not this kernel (docs/files-machine.md), and
  #   losos-files opens drives there. All of the mount actions, by prefix.
  # - homed, where it takes a whole user record or a key that signs one: a
  #   record says where the home goes and which groups it is in.
  #   losos-account (accounts.nix) makes and changes accounts instead.
  #   People still change their own name, password and security keys, and
  #   an administrator still removes an account.
  security.polkit.extraConfig = ''
    // Settings' Network switches, started through losos-system. The person
    // at the screen may change them without a password, as they change
    // Wi-Fi. Any other unit still asks an administrator.
    polkit.addRule(function (action, subject) {
      if (
        action.id !== "org.losos1.system.manage-units" ||
        !subject.local ||
        !subject.active ||
        action.lookup("verb") !== "start"
      ) {
        return polkit.Result.NOT_HANDLED;
      }
      var unit = action.lookup("unit");
      var own = ["losos-schizo@on.service", "losos-schizo@off.service"];
      if (own.indexOf(unit) >= 0) {
        return polkit.Result.YES;
      }
      if (unit.indexOf("losos-adblock-encrypted-dns@") === 0) {
        return polkit.Result.YES;
      }
      return polkit.Result.NOT_HANDLED;
    });
    polkit.addRule(function (action, subject) {
      var prefixes = [
        "org.freedesktop.machine1.",
        "org.freedesktop.import1.",
        "org.freedesktop.portable1.",
        "org.freedesktop.udisks2.filesystem-mount",
      ];
      var refused = [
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
        "org.freedesktop.home1.create-home",
        "org.freedesktop.home1.update-home",
        "org.freedesktop.home1.manage-signing-keys",
      ];
      if (
        refused.indexOf(action.id) >= 0 ||
        prefixes.some(function (prefix) {
          return action.id.indexOf(prefix) === 0;
        })
      ) {
        return polkit.Result.NO;
      }
      return polkit.Result.NOT_HANDLED;
    });
  '';
}
