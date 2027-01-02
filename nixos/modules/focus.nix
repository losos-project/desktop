# Focus mode (docs/focus-mode.md): while a game, or a program for CAD,
# 3D, video or music, is open, the work the desktop does in the background
# waits, and carries on once the last of them has closed. fullscreen.nix
# does the same for a window that fills the screen.
#
# GameMode is the switch, because games already ask it for exactly this
# (Steam's `gamemoderun %command%`, Lutris, Heroic, Feral's ports), and
# derisk asks it on behalf of every program whose desktop entry says it is
# one of those. Its custom start and end scripts run `losos-focus start`
# and `stop` (src/losos-focus), which freeze the person's background.slice
# and start losos-focus@<user>.service, which freezes the system's
# losos-background.slice; both stop the timers that would start more, and
# the system's half stops Ollama, whose model holds gigabytes of memory a
# game wants. Frozen, not stopped: a backup halfway through
# resumes where it was instead of starting again.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  focus = lib.getExe pkgs.losos-focus;
  cfg = config.losos.focus;
  # The person's half: systemd's own background.slice, for work nobody is
  # waiting on. derisk's file index answers the palette on a thread of its
  # own, so the palette lists files by name alone until it thaws.
  # losos-ping and losos-boxes, which not every build has, are moved by
  # the modules that make them, as are the system's losos-catalogues
  # and losos-notch.
  userUnits = [
    "derisk-index"
    "losos-backup"
    "losos-backup-now"
    "app-windows-downloads"
  ];
  background.serviceConfig.Slice = "losos-background.slice";
  # Updates that have begun run on, in a slice that gets the processor and the
  # disk only when nobody else wants them.
  updates =
    lib.genAttrs
      (
        [
          "systemd-sysupdate-update"
          "systemd-sysupdated"
        ]
        ++ map (remote: "flatpak-${remote}-install") (lib.attrNames (config.losos.flatpak.apps or { }))
      )
      (_: {
        serviceConfig.Slice = "updates.slice";
      });
  # The system's half, for one person (%i).
  hold = units: {
    description = "Hold background work while %i is in focus mode";
    serviceConfig = {
      Type = "exec";
      ExecStartPre = "${focus} system pause ${toString units}";
      # Until %i stops it, or logs out without GameMode running its end
      # script, so the system's work never stays frozen until the next
      # boot.
      ExecStart = "${focus} system hold %i";
      # Also after a failed start, so nothing stays half frozen. It leaves
      # everything as it is while another focus holds.
      ExecStopPost = "${focus} system resume";
    };
  };
in
{
  imports = [ ./focus-timers.nix ];

  environment.systemPackages = [ pkgs.losos-focus ];

  programs.gamemode = {
    enable = true;
    settings = {
      # Whether the screen may blank or lock stays the program's to say,
      # through Wayland's idle inhibitor, which derisk honours: a CAD
      # session left for lunch still locks. GameMode would ask
      # org.freedesktop.ScreenSaver, which nothing here serves.
      general.inhibit_screensaver = 0;
      custom = {
        start = "${focus} start --by gamemode ${toString cfg.userTimers}";
        end = "${focus} stop --by gamemode";
      };
      # GPU clocks stay as the driver sets them (gpu-helper is not
      # granted below either): overclocking is the person's to choose.
    };
  };

  systemd.slices.losos-background = {
    description = "Background work focus mode holds";
  };
  systemd.slices.updates = {
    description = "Updates";
    sliceConfig = {
      CPUWeight = "idle";
      IOWeight = 1;
    };
  };

  systemd.services = lib.mkMerge [
    updates
    {
      losos-adblock-update = background;
      flatpak-flathub-catalogue = background;
      flatpak-flatpark-catalogue = background;
      fwupd-refresh = lib.mkIf config.services.fwupd.enable background;
      logrotate = lib.mkIf config.services.logrotate.enable background;
      fstrim = lib.mkIf config.services.fstrim.enable background;
      podman-prune = lib.mkIf config.virtualisation.podman.autoPrune.enable background;
    }
    {
      # A game wants the memory of Ollama's model. A fullscreen window may be
      # an app that asks the model something, so there it runs on.
      "losos-focus@" = hold (
        cfg.systemTimers ++ lib.optional config.services.ollama.enable "ollama.service"
      );
      "losos-fullscreen@" = hold cfg.systemTimers;
    }
  ];

  systemd.user.services = lib.genAttrs userUnits (_: {
    serviceConfig.Slice = "background.slice";
  });

  # Before pm.nix's last rule, which refuses every systemd action to anyone
  # but pm. A person on this seat may start and stop their own focus unit
  # and nothing else; it only pauses background work and takes no
  # argument. GameMode's helpers set the processor's governor and turn the
  # split-lock slowdown off for a game, which its own rule grants to a
  # `gamemode` group that homed accounts are not in.
  security.polkit.extraConfig = ''
    polkit.addRule(function (action, subject) {
      if (!subject.local || !subject.active) {
        return polkit.Result.NOT_HANDLED;
      }
      if (
        action.id === "org.freedesktop.systemd1.manage-units" &&
        ["losos-focus@", "losos-fullscreen@"].some(function (unit) {
          return action.lookup("unit") === unit + subject.user + ".service";
        }) &&
        (action.lookup("verb") === "start" || action.lookup("verb") === "stop")
      ) {
        return polkit.Result.YES;
      }
      if (
        action.id === "com.feralinteractive.GameMode.governor-helper" ||
        action.id === "com.feralinteractive.GameMode.procsys-helper"
      ) {
        return polkit.Result.YES;
      }
      return polkit.Result.NOT_HANDLED;
    });
  '';
}
