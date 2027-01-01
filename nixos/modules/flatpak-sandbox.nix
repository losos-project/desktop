# What every Flatpak app is let do, whatever it asks for
# (docs/flatpak-sandbox.md). The system calls and Landlock are in the patches
# of nixos/pkgs/flatpak-hardened.nix and bubblewrap-hardened.nix.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # Flatpak reads this before the overrides of the computer and the person,
  # so theirs win: `flatpak override --user --filesystem=home <app>` gives
  # one app the home folder back.
  overrides = (pkgs.formats.ini { }).generate "flatpak-overrides" {
    Context = {
      # No file of the person's that they did not pick for the app. Its home
      # is ~/.var/app/<app>/home, where what it writes stays. Only the patched
      # Flatpak knows `@home`.
      #
      # What derisk writes there makes apps look like the desktop
      # (docs/themes.md): the themes, and which one to use. They may read it.
      filesystems =
        "!host:reset;~/.themes:ro;xdg-config/gtk-4.0:ro;xdg-config/Kvantum:ro;"
        + lib.concatMapStrings (folder: "${folder}:ro;") config.losos.flatpakReads;
      persistent = "@home;";
      # The whole of a bus, with no proxy between, and the keys to other
      # computers.
      sockets = "!session-bus;!system-bus;!ssh-auth;!gpg-agent;";
    };
    # Each of these starts programs outside the sandbox, answers for the
    # person, or has every app's passwords.
    "Session Bus Policy" = {
      "org.freedesktop.Flatpak" = "none";
      "org.freedesktop.impl.portal.PermissionStore" = "none";
      "org.freedesktop.secrets" = "none";
      "org.freedesktop.systemd1" = "none";

      # Where Qt apps and LibreOffice say which menus the top bar shows. derisk
      # answers it, and takes from an app only what is about its own windows.
      "com.canonical.AppMenu.Registrar" = "talk";
    };
  };

  # One app may not take the whole computer: a fork bomb ends at the first,
  # and an app that eats memory slows itself down at the second.
  limits =
    kind:
    pkgs.writeText "losos-limits.conf" ''
      [${kind}]
      TasksMax=8192
      MemoryHigh=75%
    '';
in
{
  options.losos.flatpakReads = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    default = [ ];
    description = ''
      Folders of the image that every Flatpak app may read. Nothing of the
      person's belongs here.
    '';
  };

  config = {
    environment.etc."flatpak/overrides/global".source = overrides;

    # The units of apps: Flatpak's own, and the desktop's.
    systemd.packages = [
      (pkgs.linkFarm "losos-app-limits" {
        "etc/systemd/user/app-flatpak-.scope.d/losos-limits.conf" = limits "Scope";
        "etc/systemd/user/app-derisk-.service.d/losos-limits.conf" = limits "Service";
      })
    ];
  };
}
