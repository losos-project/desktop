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
      install = "systemd-sysupdate.service";
      reboot = "systemd-sysupdate-reboot.service";
    };
  };

  # Two more programs would hand an administrator a root shell for their
  # password: pkexec, which is in the image for GameMode's helpers
  # (focus.nix), and machined's `machinectl shell root@.host`. The helpers
  # have polkit actions of their own, so refusing pkexec's general one
  # leaves them alone. reply-password is the one other program in the image
  # with such an action, systemd's, which nothing here runs.
  security.polkit.extraConfig = ''
    polkit.addRule(function (action, subject) {
      var refused = [
        "org.freedesktop.policykit.exec",
        "org.freedesktop.systemd1.reply-password",
        "org.freedesktop.machine1.host-shell",
        "org.freedesktop.machine1.host-open-pty",
      ];
      if (refused.indexOf(action.id) >= 0) {
        return polkit.Result.NO;
      }
      return polkit.Result.NOT_HANDLED;
    });
  '';
}
