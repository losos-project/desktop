# derisk, as a tree of systemd user units.
#
# derisk (github.com/dasmatus/derisk) replaces GNOME. It launches every app as
# a transient unit in app-graphical.slice, binds its own derisk-session.target
# to graphical-session.target, and serves its agent socket from a
# socket-activated user unit, so `systemctl --user status` still describes
# the desktop and systemd-oomd can still act on one application's cgroup.
#
# derisk drives the display itself: with no Wayland or X11 session to nest in,
# its compositor takes the seat's GPU and input devices from logind and
# scans out through DRM/KMS, for the login screen and the session alike.
{ lib, pkgs, ... }:

{
  imports = [
    ./display-manager.nix
    ./desktop-services.nix
    ./xwayland.nix
  ];

  # derisk-session.target, derisk-agent.socket and derisk-agent.service,
  # and derisk-index's socket and service. The index starts with the
  # graphical session, so home is indexed by the time the palette asks;
  # the units' [Install] sections mean nothing to NixOS, so the wants are
  # here. Not derisk-session.target: nothing requires it, so it stops
  # itself as soon as it is reached and would take the index with it.
  systemd.packages = [
    pkgs.derisk
    pkgs.derisk.index
  ];
  systemd.user.services.derisk-index = {
    wantedBy = [ "graphical-session.target" ];
    # The text of PDFs, which derisk-index reads through pdftotext under a
    # deadline. On the service's PATH alone: nothing else in the image
    # needs poppler's tools.
    path = [ pkgs.poppler-utils ];
  };

  # Generate the PAM stack used by derisk's lock screen. With homed enabled,
  # NixOS includes pam_systemd_home in this service.
  security.pam.services.derisk = { };

  # Locking on idle and before sleep is derisk's: it runs swayidle, which
  # holds logind's sleep delay inhibitor until derisk says its lock screen
  # is up (derisk's README, "Idle"). A system oneshot running `loginctl
  # lock-sessions` Before=sleep.target could not do that, since logind's
  # Lock signal returns before anything is drawn.

  # derisk's Files, Settings, Text Editor, System Monitor and Calculator are
  # built into the derisk binary, which replaces GNOME's Files. Its terminal,
  # derisk-terminal, is a package of its own. It replaced foot, which the
  # image shipped only because derisk had no terminal of its own.
  # derisk draws every icon in its chrome and apps from the icon theme the
  # derisk theme names, tinted grey; its built-in themes name Papirus-Dark
  # and Papirus. A theme that lacks an icon falls back through its Inherits=
  # chain and then Papirus, so Papirus stays in the image whatever theme is
  # set; without any of them derisk falls back to glyphs.
  environment.systemPackages = [
    pkgs.derisk
    pkgs.derisk.terminal
    # `derisk-index search ...` asks the index from a terminal.
    pkgs.derisk.index
    pkgs.papirus-icon-theme
    # The cursor theme, with the middle-finger hand on hover (below).
    pkgs.losos-phinger-cursors
    # derisk starts it to learn when nobody uses the session (above).
    pkgs.swayidle
  ];

  # Text and source files open in derisk's Text Editor, folders in Files,
  # screenshots and other pictures in the Image Viewer, and a .flatpakref or
  # .flatpakrepo in the Store, the types each claims in its desktop entry
  # (pkgs/derisk.nix installs all four). Read from
  # derisk's source, at the commit flake.lock pins (pkgs/sources.nix), so a
  # type added there is a default here without a second list to keep.
  xdg.mime.defaultApplications =
    let
      deriskSource = import ../pkgs/sources.nix;
      claims =
        app:
        let
          entry = builtins.readFile "${deriskSource.derisk}/crates/derisk-apps/data/org.derisk.${app}.desktop";
          line = lib.findFirst (lib.hasPrefix "MimeType=") "MimeType=" (lib.splitString "\n" entry);
        in
        lib.genAttrs (lib.filter (t: t != "") (lib.splitString ";" (lib.removePrefix "MimeType=" line))) (
          _: "org.derisk.${app}.desktop"
        );
    in
    claims "editor" // claims "files" // claims "store" // claims "viewer";

  # Phinger is the cursor theme, the light cursors on derisk's dark theme and
  # the dark ones on its light theme, and the hand over links and buttons is
  # Phinger's middle finger (pkgs/losos-phinger-cursors.nix, docs/cursor-theme.md).
  # The compositor reads XCURSOR_THEME once when it starts, and it is the
  # one drawing the pointer for the login screen, the chrome and every
  # Wayland client, so the greeter and the session get the name here, through
  # PAM, as they get the rest of the environment. Apps derisk launches get the
  # name of the theme in use from derisk instead, which is what lets a
  # theme file name another one.
  environment.sessionVariables.XCURSOR_THEME = lib.mkDefault "phinger-cursors-light";

  # derisk-terminal draws with the theme's monospace family through its Nerd
  # Font build, the same letters with the icons prompts and TUIs print. Hack
  # is the theme's default; the symbols-only Nerd Font gives the icons to a
  # theme that names another family.
  #
  # Inter is the theme's interface font, the one the LosOS web interface is
  # drawn in. That interface asks for the system UI font, and fontconfig
  # answers sans-serif, so making Inter sans-serif here also gives it to
  # what does not read derisk's theme: Danube's pages, Flatpak apps and
  # every `system-ui` stylesheet. derisk's shell and apps look it up
  # by name, so it has to be installed here.
  fonts.packages = [
    pkgs.inter
    pkgs.nerd-fonts.hack
    pkgs.nerd-fonts.symbols-only
  ];
  fonts.fontconfig.defaultFonts.sansSerif = [ "Inter" ];
}
