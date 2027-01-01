# The session on tty1: `derisk installer`, and what it tells the backend about
# the release to install and where to find it.
{
  config,
  lib,
  pkgs,
  losos,
  releaseDisk,
  ...
}:

let
  # Papirus without what nixpkgs propagates with it: breeze-icons, which
  # Papirus inherits from for KDE's icon names, and through it Qt. Neither
  # draws a single icon derisk asks for, and Qt alone would double the ISO.
  papirus = pkgs.papirus-icon-theme.overrideAttrs {
    propagatedBuildInputs = [ pkgs.hicolor-icon-theme ];
  };
in
{
  # The installer is a logind session on tty1, as the login screen is on the
  # installed system, so derisk can take the display and input devices
  # through libseat. It runs as root: its backend partitions disks.
  #
  # This was `losos-installer` alone, a terminal interface on the same tty.
  # derisk draws the pages now, the same ones first-boot setup is made of,
  # so the installer works with a mouse, a touchscreen and a small
  # screen, and losos-installer is only the backend it starts.
  systemd.defaultUnit = "graphical.target";

  systemd.services.derisk-installer = {
    description = "LosOS Desktop installer";
    wantedBy = [ "graphical.target" ];
    # After Plymouth has let go of the display, as the login screen is on
    # the installed system (display-manager.nix).
    after = [
      "systemd-user-sessions.service"
      "systemd-logind.service"
      "systemd-vconsole-setup.service"
      "plymouth-quit.service"
    ];
    conflicts = [ "getty@tty1.service" ];

    # No `path`: PAMName= below opens a session whose pam_env replaces PATH
    # with the system profile's, so nothing listed here reached the backend
    # (backend.nix carries it instead).

    environment = {
      # What pam_systemd records as the session's type.
      XDG_SESSION_TYPE = "wayland";
      # The icon theme derisk's built-in themes name, for the keyboard
      # toggle and the page icons. Named directly: minimal.nix leaves icons
      # out of the system profile, and a service has no profile anyway.
      # The logo's icon the same.
      XDG_DATA_DIRS = "${papirus}/share:${config.losos.branding.icons}/share";
    }
    # Where an error alert's section is published. The alert prints the
    # address for reading on another device: the live system has no browser
    # (docs.nix).
    // lib.optionalAttrs (losos.docsUrl != null) {
      MCSAPI_DOCS_URL = losos.docsUrl;
    };

    serviceConfig = {
      ExecStart =
        lib.escapeShellArgs [
          config.system.build.installerSession
          "serve"
          "--name"
          config.losos.branding.name
          "--repart-definitions"
          losos.repartDefinitions
          "--sysupdate-definitions"
          losos.sysupdateTemplates
          "--esp"
          losos.esp
          "--medium"
          "/iso"
          "--work"
          "/run/losos-installer"
          "--source"
          losos.baseUrl
          "--local-source"
          releaseDisk
          # Root, /home and swap, for an install that makes them itself
          # (docs/installer.md, "The Store's catalogue").
          "--root-definitions"
          losos.rootDefinitions
          "--swap"
          losos.swap
        ]
        # Which GitHub release assets make up each of the channel's files,
        # when the OS updates through that index (update-source.nix), so an
        # install from the channel fetches them itself.
        +
          lib.optionalString (losos.updateIndex != null)
            " ${lib.escapeShellArgs [
               "--index"
               losos.updateIndex
             ]}"
        # The GitHub release of the version and cadence this ISO was built
        # as, which an online install reads instead of the channel's newest
        # when it can find it (docs/installer.md).
        +
          lib.optionalString (losos.releaseRepo != null)
            " ${lib.escapeShellArgs [
               "--release-repo"
               losos.releaseRepo
               "--release-version"
               losos.version
               "--release-channel"
               losos.channel
             ]}"
        # A failed install can be reported as an issue, after the person signs
        # in to GitHub with this App's device flow (docs/installer.md).
        +
          lib.optionalString (losos.reportClientId != null && losos.reportRepo != null)
            " ${lib.escapeShellArgs [
               "--report-client-id"
               losos.reportClientId
               "--report-repo"
               losos.reportRepo
             ]}"
        # Limine into the installed disk's MBR and BIOS boot partition, so a
        # legacy BIOS PC starts it as UEFI firmware does (bios.nix).
        +
          lib.optionalString (losos.biosBoot != null)
            " ${lib.escapeShellArgs [
               "--bios-boot"
               losos.biosBoot
             ]}";
      PAMName = "derisk-installer";
      User = "root";
      TTYPath = "/dev/tty1";
      TTYReset = true;
      TTYVHangup = true;
      TTYVTDisallocate = true;
      UtmpIdentifier = "tty1";
      UtmpMode = "user";
      StandardInput = "tty-fail";
      # derisk and the tools its backend runs log to the journal; the log
      # pane on the last page shows the tools' output from the backend.
      StandardOutput = "journal";
      StandardError = "journal";
      # A crash is still a crash; the next person to look at the screen
      # should find the installer there.
      Restart = "always";
      RestartSec = 1;
    };
  };

  security.pam.services.derisk-installer.startSession = true;
}
