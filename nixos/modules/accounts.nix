# Users do not exist until someone makes one, and then a user IS a LUKS volume.
#
# There is no human user in users.users and no /etc/passwd entry for one. A
# person is a systemd-homed record: a signed identity plus an encrypted home
# image on the /home partition, created with homectl. The display manager
# and its PAM stack see them through NSS, answered by nss-systemd from
# systemd-userdbd. The reason is the update model: /etc can be reset
# (disk.nix) and a user who lived there would go with it, while a homed user
# travels with their own home area.
#
# This is also where NixOS closes a gap the pm tree never did. That tree
# shipped no PAM configuration at all -- Linux-PAM's tarball carries none and
# gdm installed none -- so docs/limits.md had to say that nothing in the image
# could authenticate anyone. NixOS generates the PAM stack, and with homed
# enabled it puts pam_systemd_home into all four management groups of every
# service, which is the condition for a login to actually open the home area
# rather than succeed and find it locked.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  imports = [ ./admin-call.nix ];

  services.homed = {
    enable = true;

    # The first user is made by first-boot setup (setup.nix), on the seat,
    # before any login screen is reachable. Without one a fresh install would
    # reach the login screen with nobody to log in as, because there is no
    # useradd here and no account in the image.

    settings.Home = {
      # LUKS, stated rather than inherited: it is the whole design that the
      # user's volume is the encrypted thing, while root is not.
      DefaultStorage = "luks";
      DefaultFileSystemType = "ext4";
    };
  };

  # homed's console wizard used to ask for that user here, with the group
  # prompt turned on so the first user could be put in wheel. setup.nix
  # replaced it with derisk's pages, which always make the first user an
  # administrator, and keeps the wizard only as a fallback for a machine
  # derisk cannot draw on.

  # Adding someone, renaming them and saying who is an administrator
  # (docs/users.md). It takes a name, a password and a role; where the home
  # goes and its groups are this computer's to say.
  losos.adminCalls.losos-account = {
    command = "${pkgs.losos-login-bridge}/libexec/losos-account";
    verbs = [
      "create"
      "rename"
      "administrator"
      "standard"
    ];
    purpose = "add or change an account";
    # homectl and userdbctl.
    path = [ config.systemd.package ];
  };

  # The homed module turns on userdbd, which serves homed's records over
  # Varlink, and NixOS's nscd (nsncd, a stateless forwarder), through which
  # glibc finds nss-systemd in the store. Neither is restated here.

  # polkit looks people's groups up through nscd as well. When nscd is slow to
  # answer or restarts, glibc looks by itself, and finds nss-systemd only with
  # this path. Without it wheel is empty for polkit's next hundred or so
  # lookups, and an administrator is asked for root's password, which nobody
  # has.
  systemd.services.polkit.environment.LD_LIBRARY_PATH = config.system.nssModules.path;

  # nsncd asks for computers' names too. Without a network each of those takes
  # a worker until resolved gives up, and with its 8 all taken for 10 seconds
  # nsncd stops, for as long as their lookups last: no person is known then,
  # so nobody can sign in, and first-boot setup hangs. A worker is a thread
  # that waits, so there can be many.
  systemd.services.nscd.environment.NSNCD_WORKER_COUNT = "256";

  # No root password and no root login. Administration is `losos-system`, which
  # asks polkit, which asks a wheel member to authenticate as themselves
  # (system-control.nix names them; they are not in /etc/group).
  #
  # NixOS refuses a configuration in which neither root nor any wheel user in
  # users.users can log in, to stop people locking themselves out. Every
  # administrator here is a homed user the NixOS module system never sees, so
  # that check cannot be satisfied and is turned off rather than defeated with
  # a password nobody should have. The way back in when no administrator can
  # sign in is the recovery shell docs/troubleshooting.md describes, which
  # takes someone at the machine.
  users.allowNoPasswordLogin = true;

  # No sudo, no su, no run0. Each of them made the person typing root;
  # the system service does the work as its own user instead, and only manages
  # units and updates: nothing a session can reach runs a command as root.
  # systemd still carries the run0 binary, but polkit refuses to let anyone
  # but the service and root manage units (system-control.nix), so it can no
  # longer start anything. su is a setuid wrapper NixOS's shadow module
  # always adds; this turns it off on the host, and the guests, which have no
  # system service, keep it (userland.nix).
  security.sudo.enable = false;
  security.run0.enable = false;
  security.wrappers.su.enable = false;
}
