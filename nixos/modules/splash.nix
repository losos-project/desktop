# The boot screen: Plymouth, with a theme (nixos/branding/splash.script)
# that draws the logo on the dark ground, its salmon swimming, the
# system's name under it and a line that grows as the boot gets on, and
# fades each of them in and out. Imported by the
# PC image (default.nix) and by the installer's live system, which then
# reads "LosOS Desktop installer is starting" (docs/boot-loaders.md).
#
# The whole start is one picture: Limine's menu on the same ground with the
# same logo (limine.nix), then the UKI's own splash, which systemd-stub
# shows while the kernel and initrd load, then Plymouth from the initrd on,
# until the login screen or the installer takes the display. Plymouth comes
# back at shutdown and says the machine is restarting or shutting down.
#
# Plymouth draws on the display it finds in its first seconds, which on a
# UEFI PC is the firmware's framebuffer, in the mode Limine left. A BIOS
# machine keeps Limine's video mode for the kernel, so the splash is the
# same picture there too. Without either, Plymouth runs in text mode. Esc shows the boot
# log, and Esc again hides it.
#
# The pictures and the Plymouth plumbing come from losos-project/common
# (losos.common.branding); what the screen draws and says is the desktop's.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  plymouth = config.boot.plymouth.package;
  name = config.system.nixos.distroName;
  inherit (config.losos.common.branding) art palette;

  # The desktop's own logo: LosOS's salmon in front of a monitor.
  logo = import ../branding/logo.nix {
    inherit pkgs;
    inherit (config.losos.common.branding) salmon;
  };

  # One stroke of the salmon's tail, at Plymouth's 50 frames a second each
  # shown three times: one stroke a second, an unhurried swim.
  swimFrames = 16;
  swim = art.swim { frames = swimFrames; };
  frameName = i: "swim-${lib.fixedWidthNumber 2 i}.png";

  # The logo above the name on black, which systemd-stub centres on a
  # screen it clears to black, so nothing frames it.
  stubSplash = art.card {
    name = "losos-splash.bmp";
    size = "480x320";
    ground = "black";
    box = "300x200";
    top = 20;
    format = "bmp";
    lines = [
      {
        text = name;
        y = 236;
        size = 30;
        colour = palette.ink;
        bold = true;
      }
    ];
  };
in
{
  # What common draws every still boot picture from: Limine's menu, GRUB's
  # and the stub's splash below.
  losos.common.branding.mark = "${logo}/logo.png";

  # Plymouth, the theme's fonts and a quiet console come with
  # losos-project/common's boot screen; the drawing code is the desktop's
  # own (nixos/branding/splash.script).
  losos.common.branding.splash = {
    enable = true;
    script = ../branding/splash.script;
    description = "The logo with its salmon swimming, the system's name and how far the boot has got";
    variables = {
      inherit name;
      swim_frames = swimFrames;
    };
    images = {
      "monitor.png" = "${logo}/monitor.png";
    }
    // lib.listToAttrs (
      lib.genList (i: {
        name = frameName i;
        value = "${swim}/${lib.fixedWidthNumber 2 i}.png";
      }) swimFrames
    );
    swatches = { inherit (palette) accent; };
  };

  # Plymouth, patched: a start could stop before the login screen until someone
  # pressed a key (the patch says why). The rest is the option's own default.
  boot.plymouth.package =
    (pkgs.plymouth.override { systemd = config.boot.initrd.systemd.package; }).overrideAttrs
      (old: {
        patches = old.patches ++ [ ../patches/plymouth-tty-read.patch ];
      });

  # The logo again while the kernel loads, from the UKI's .splash section,
  # so the screen does not go black between Limine and Plymouth.
  boot.uki.settings.UKI.Splash = "${stubSplash}";

  # Errors only, so systemd does not write over the splash either (the
  # kernel's level is common's). Every message is still in the journal and
  # behind Esc.
  boot.kernelParams = [
    "udev.log_level=3"
    # systemd's "[  OK  ] Started ..." lines only when a unit fails or the
    # boot stalls, so nothing scrolls past before Plymouth takes the screen.
    "rd.systemd.show_status=auto"
    "systemd.show_status=auto"
  ];

  # The splash fades out to the bare ground before Plymouth lets go of the
  # screen: the theme hears losos-fade-out, and the half-second wait covers
  # its 20 refreshes with a little to spare for a slow machine. At boot the
  # progress line fills and stays, for the login screen to start from. That
  # last frame, the ground and the line, then stays on the screen until the
  # login screen or the installer draws its first (display-manager.nix and the
  # installer order themselves after this), rather than a moment of black
  # console between the two. Plymouth fades in by itself when it starts, at
  # boot and at shutdown alike.
  systemd.services.plymouth-quit.serviceConfig = {
    # Only when Plymouth is showing anything, so a boot without the splash
    # does not wait for a fade nobody sees. Every step has a limit of its own,
    # together below the unit's: at the unit's systemd skips the steps left,
    # Plymouth keeps the display from the login screen for good, and the
    # failed unit costs an update its good mark (boot.nix).
    TimeoutStartSec = "2min";
    ExecStartPre = "-${pkgs.coreutils}/bin/timeout 5 ${pkgs.writeShellScript "losos-splash-fade-out" ''
      ${plymouth}/bin/plymouth --ping || exit 0
      ${plymouth}/bin/plymouth update --status=losos-fade-out
      exec ${pkgs.coreutils}/bin/sleep 0.5
    ''}";
    ExecStart = [
      ""
      "-${pkgs.coreutils}/bin/timeout 30 ${plymouth}/bin/plymouth quit --retain-splash"
    ];
    # The quit returns before plymouthd is gone. Until then the kernel hands it
    # the login screen's VT switch, it exits without answering, and the switch
    # never happens: no login screen. So this unit ends when the process has.
    # One that is still there after a minute is killed, since it would hold the
    # VT and the display for as long as it lives.
    ExecStartPost = [
      "-${pkgs.coreutils}/bin/timeout 60 ${pkgs.procps}/bin/pidwait --exact plymouthd"
      "-${pkgs.procps}/bin/pkill --signal KILL --exact plymouthd"
    ];
  };
}
