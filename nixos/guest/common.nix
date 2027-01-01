# What every machine template the image ships has in common
# (docs/hypervisor.md, "The guest template"): default.nix, the LosOS guest,
# and boxes.nix, the LosOS boxes machine, import this and add their apps.
# machines.nix in the OS evaluates each one in losos.machines.guests with
# the image's own package set, sets `losos.guest.name` to its name there,
# and turns `system.build.image` into share/losos/machines/<name>.qcow2, which
# derisk's Machines app offers when a machine is made and `losos-machine
# create` installs.
#
# A guest has no screen and no session. Its apps' windows go to the host's
# desktop through one waypipe server, which the guest's user runs from boot
# and which carries each app's Wayland connection to the host over vsock; the
# host knows which machine a window is from by the vsock address it
# was given. The host starts apps here through the QEMU guest agent and
# `losos-guest-run`, and nothing else in the guest listens for the host.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  # The one account in the guest, whose apps the desktop shows. Nobody logs
  # in as it: it has no password, and its systemd manager runs from boot
  # (linger), which is where the waypipe server and every app run.
  user = "user";

  guestRun = pkgs.writeShellApplication {
    name = "losos-guest-run";
    runtimeInputs = with pkgs; [
      coreutils
      e2fsprogs
      gawk
      gnused
      # The machine's own, or a second systemd comes along.
      config.systemd.package
      util-linux
    ];
    text = builtins.replaceStrings [ "@user@" "@display@" ] [ user "wayland-0" ] (
      builtins.readFile ./losos-guest-run.sh
    );
  };

  # GTK's portal without the one for the wallpaper, which is the host's to
  # change: that one part brings GNOME's desktop library, GTK 4 and every
  # codec of GStreamer.
  portalGtk = pkgs.xdg-desktop-portal-gtk.overrideAttrs (old: {
    mesonFlags = (old.mesonFlags or [ ]) ++ [ "-Dwallpaper=disabled" ];
    buildInputs = lib.remove pkgs.gnome-desktop old.buildInputs;
  });

  inherit (config.losos.guest) name;
in
{
  imports = [
    "${modulesPath}/profiles/qemu-guest.nix"
    ./common/disk.nix
    ./common/network.nix
    ./common/display.nix
    ./common/kernel.nix
    # The same browser as the host, which opens a link in any machine.
    ../modules/danube.nix
    # The folders apps expect in the user's home, made as on the host.
    ../modules/home-folders.nix
    # uutils, sudo-rs's su and Sequoia's gpg, as on the host.
    ../modules/userland.nix
    # The host's security keys and smart card readers.
    ./tokens.nix
    # The Slovak eID klient, downloaded on its first start.
    ./eid.nix
    # The portals' dialogs, from the portal machine.
    ../modules/portal-backend.nix
    # The host's fonts, so a machine's windows are lettered like its own.
    ../modules/fonts.nix
  ];

  options.losos.guest.name = lib.mkOption {
    type = lib.types.str;
    description = ''
      The template's name: the qcow2's file name under
      share/losos/machines, which pm records as the machine's template, and
      the guest's host name and root partition label.
    '';
  };

  config = {
    system.stateVersion = "26.05";
    networking.hostName = name;

    # Nothing in the guest builds or switches: it is a template, and a machine
    # made from it keeps what its owner changes on its own disk.
    nix.enable = false;
    documentation.enable = false;
    # It looks an unknown command up in a list of Nix's packages, to say how
    # to install it with Nix.
    programs.command-not-found.enable = false;

    services.qemuGuest.enable = true;

    users.users.${user} = {
      isNormalUser = true;
      uid = 1000;
      linger = true;
    };

    # Portals for the apps. The ones with a dialog that sees the person's
    # files or screen (opening and saving a file, saying yes to an app, a
    # screenshot, the wallpaper) are the portal machine's, through the
    # host, which copies the files picked for an app in here and writes
    # them back when it saves (docs/portal-machine.md). The others with a
    # dialog are derisk's, drawn through the guest's waypipe: picking an app
    # of this machine's to open a file in, adding one, and printing. GTK's
    # backend does those without one.
    losos.portalBackend = {
      enable = true;
      inMachine = true;
    };
    xdg.portal = {
      enable = true;
      extraPortals = [
        portalGtk
        pkgs.derisk.portal
      ];
      config.common = {
        default = "gtk";
        "org.freedesktop.impl.portal.FileChooser" = "losos";
        "org.freedesktop.impl.portal.Access" = "losos";
        "org.freedesktop.impl.portal.Account" = "losos";
        "org.freedesktop.impl.portal.Screenshot" = "losos";
        "org.freedesktop.impl.portal.Wallpaper" = "losos";
        "org.freedesktop.impl.portal.AppChooser" = "derisk";
        "org.freedesktop.impl.portal.DynamicLauncher" = "derisk";
        "org.freedesktop.impl.portal.Print" = "derisk";
      };
    };
    # It asks for the passwords of GPG and of a keyring too, in place of
    # gcr's prompt, which GnuPG's module brings: the first one counts.
    services.dbus.packages = lib.mkBefore [ pkgs.derisk.portal ];

    # A captive portal is the host's to deal with: the guest is behind
    # the host's NAT.
    losos.captivePortal.enable = false;

    environment.systemPackages = [
      guestRun
      # The host's terminal, without the rest of derisk. With no GPU in the
      # machine it draws in software into the shared memory waypipe carries.
      pkgs.derisk.terminal
      pkgs.adwaita-icon-theme
    ];
  };
}
