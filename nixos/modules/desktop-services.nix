# The system services a derisk session and its apps use: Bluetooth, power,
# sound, drives, the keyring, portals, oomd, firmware updates and Mesa.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  # What GNOME's module used to switch on, kept where something in the session
  # still uses it. Audio for every app. udisks2 and upower are bus-activated
  # and back disks apps and the overview's battery widget; udisks2 mounts
  # nothing (system-control.nix). The keyring is the Secret Service every app
  # that stores a password asks for.
  #
  # Portals are derisk's and GTK's. derisk's backend answers what only the
  # session knows: the appearance from its theme, screenshots, the wallpaper
  # and which apps have windows. Its Files is the file picker, and every
  # other dialog is its own too; GTK's does the portals without one. Which
  # backend gets which portal is
  # derisk's derisk-portals.conf, taken from the package rather than restated
  # here. Screen sharing is
  # xdg-desktop-portal-wlr's, over the compositor's capture protocols; it
  # asks which screen or window through `derisk choose`, a dialog in the
  # session, named by the config below for XDG_CURRENT_DESKTOP=derisk.
  #
  # Bluetooth and power profiles are derisk Settings' Bluetooth page and its
  # Power mode row, which run bluetoothctl and powerprofilesctl; both
  # modules put those on PATH. The command palette's "Power Mode" rows run
  # the same powerprofilesctl. bluetooth.service starts only where
  # /sys/class/bluetooth exists, so a machine without an adapter runs
  # nothing. geoclue stays off: nothing in derisk asks for a location.
  hardware.bluetooth.enable = true;
  services.power-profiles-daemon.enable = true;
  services.pipewire = {
    enable = true;
    pulse.enable = true;
  };
  services.udisks2.enable = true;
  services.upower.enable = true;
  # A battery that reaches critical powers the machine off. NixOS's default
  # asks for hybrid sleep, which needs hibernation, and nothing running this
  # OS hibernates (docs/hibernation.md).
  services.upower.criticalPowerAction = "PowerOff";
  # GSettings' dconf backend. GTK takes the icon theme from GSettings before
  # derisk's settings.ini, and the GTK portal backend serves it to Flatpak
  # apps, so derisk writes the theme's icon theme there; without dconf every
  # app sees GSettings' default, Adwaita (docs/nixos.md, "One icon theme").
  programs.dconf.enable = true;
  services.gnome.gnome-keyring.enable = true;
  # The keyring and GPG have another program ask for their passwords, gcr's
  # by default. derisk's portal is that program here: the first one counts.
  services.dbus.packages = lib.mkBefore [ pkgs.derisk ];
  xdg.portal = {
    enable = true;
    extraPortals = [
      pkgs.derisk
      pkgs.xdg-desktop-portal-gtk
      pkgs.xdg-desktop-portal-wlr
    ];
    configPackages = [ pkgs.derisk ];
  };
  # A GTK 3 app outside a sandbox asks the portals only when it is told to, and
  # draws its own print and file dialogs otherwise. GTK 4 asks by itself.
  environment.sessionVariables.GTK_USE_PORTAL = "1";
  # The store path, not a bare name: the portal is a user service started by
  # D-Bus, and its PATH is not the session's.
  environment.etc."xdg/xdg-desktop-portal-wlr/derisk".text = ''
    [screencast]
    chooser_type=dmenu
    chooser_cmd=${config.losos.desktop.deriskRun} derisk choose
  '';
  # Let systemd-oomd act on a desktop session before the kernel OOM killer
  # does. oomd watches cgroup pressure and kills the worst-behaved application
  # cgroup while the machine is still responsive, but only in slices that opt
  # in; this opts in every user's. NixOS sets the limit at 80% pressure on
  # user.slice. 50% is Fedora's for a desktop, where a session stalling for
  # half of every interval is already unusable.
  systemd.oomd = {
    enable = true;
    enableUserSlices = true;
  };
  systemd.slices.user.sliceConfig.ManagedOOMMemoryPressureLimit = "50%";

  # Firmware updates. fwupd itself is bus-activated; the metadata refresh
  # timer is what makes updates appear without anyone asking.
  services.fwupd.enable = true;

  # Mesa, for derisk's GLES renderer and its GBM scanout buffers.
  hardware.graphics.enable = true;

  # Nothing is needed for FIDO2. The pm tree had to add CONFIG_HIDRAW to its
  # kernel fragment; nixpkgs'
  # common-config.nix sets it, and systemd's fido_id and
  # uaccess rules do the rest. `homectl update --fido2-device=auto` works as-is.
}
