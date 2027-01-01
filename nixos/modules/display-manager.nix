# derisk as the display manager: what starts the login screen and each
# person's session, the login screen's user, and their PAM services.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # cage is gone. It ran the greeter and the session while derisk could only
  # draw nested in another compositor's window, and needed a wrapper to retry
  # on wlroots' CPU renderer when a GPU had no GL driver. derisk now scans out
  # on its own, and Mesa's software rasterizer covers a GPU without GL, so
  # there is nothing left for a kiosk compositor to do underneath it.
  #
  # The Flatpak's copy where that may be used and works, as for the login
  # screen and the sessions (derisk-from-flatpak.nix).
  derisk = [
    config.losos.desktop.deriskRun
    "--as-root"
    "derisk"
  ];

  # The same, with the card losos-kms picked (kms.nix).
  deriskWithKms = config.losos.desktop.deriskCommand;
in
{
  # derisk is the display manager too: `derisk display-manager` runs as root
  # from VT1 and does only PAM and session starts, drawing nothing. It runs
  # derisk's lock screen as the login screen (`derisk greeter`), so logging in
  # and unlocking are the same screen, and the greeter runs as its own
  # unprivileged user and talks to it over a socket only that user can open.
  # After a login it opens the user's session through the derisk-login PAM
  # service and runs the session command as them. Several people can be
  # logged in at once, each session on a free VT of its own; the greeter
  # comes back when the session on the screen ends or asks to switch user
  # (docs/users.md).
  #
  # This replaced gdm, a GNOME Shell process with its own accounts daemon and
  # session chooser, all to offer one session. greetd would also have done:
  # the greeter speaks its protocol and runs under it unchanged. But it is one
  # more daemon between derisk and PAM doing the same small job, and without
  # it nothing on the login path is anything but derisk and systemd.
  #
  # --execute makes app launches and lock/suspend/reboot real rather than
  # simulated. There is one kind of session, so no session chooser and no
  # wayland-sessions entry: the greeter is handed the command outright.
  #
  # Boot to graphical.target, which is what pulls the display manager in.
  # NixOS' display-manager module used to set this for gdm; with gdm gone the
  # default fell back to multi-user.target and VT1 stayed dark.
  systemd.defaultUnit = "graphical.target";
  systemd.services.derisk-display-manager = {
    description = "derisk display manager";
    aliases = [ "display-manager.service" ];
    wantedBy = [ "graphical.target" ];
    # VT1 is the display manager's first, as it was gdm's: no getty there.
    # Further sessions take the VTs after it that nothing has open; the
    # display manager holds one open while it starts a login screen there, so
    # logind's autovt getty never starts on it.
    conflicts = [ "getty@tty1.service" ];
    # After Plymouth has let go of the display (splash.nix), which leaves
    # its last frame there for the greeter to draw over.
    after = [
      "systemd-user-sessions.service"
      "getty@tty1.service"
      "systemd-logind.service"
      "plymouth-quit.service"
    ];
    wants = [
      "systemd-user-sessions.service"
      "losos-kms.service"
    ];
    serviceConfig = {
      ExecStart = lib.escapeShellArgs (
        derisk
        ++ [
          "display-manager"
          "--vt"
          "1"
          "--"
          deriskWithKms
          "greeter"
          "--"
          deriskWithKms
          "session"
          "--execute"
        ]
      );
      # When it failed, it starts again from the image's copy.
      ExecStopPost = "${lib.getExe pkgs.losos-derisk} failed";
      Type = "notify";
      Restart = "always";
      # Sessions live in their own logind scopes; stopping the display
      # manager should not take a logged-in desktop down with it.
      KillMode = "process";
      # Its own runtime directory, for the greeter's socket and switch.sock,
      # where a session asks for the login screen (Switch user).
      RuntimeDirectory = "derisk-dm";
      RuntimeDirectoryMode = "0711";
    };
  };

  # The greeter's user: a system user with no home and no login, whose only
  # power is asking the display manager to check a password.
  users.users.derisk-greeter = {
    isSystemUser = true;
    group = "derisk-greeter";
    description = "derisk login screen";
  };
  users.groups.derisk-greeter = { };

  # derisk-login is a full login: startSession puts pam_systemd (the logind
  # session) in it, and homed adds pam_systemd_home. derisk-greeter is the
  # greeter's own session, which only needs pam_systemd, for the logind
  # session derisk takes the display and input devices through. Its auth stack goes unused: the
  # display manager never authenticates the greeter or sets its credentials.
  security.pam.services.derisk-login.startSession = true;
  security.pam.services.derisk-greeter.startSession = true;
}
