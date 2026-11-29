# Which DRM/KMS card derisk's compositor scans out on.
#
# mcsapi's KMS backend takes MCSAPI_DRM_DEVICE when it is set (kms.rs, `gpu`),
# and otherwise picks the seat's boot GPU before asking whether any display is
# connected to it. On a hybrid machine whose boot card was handed to a VM, or
# where the firmware framebuffer is listed first, that leaves a monitor dark
# even though another card could drive it. This chooses a card that has a
# connected display, and writes the choice where the greeter and the session
# can read it: derisk starts both through PAM, whose environment does not
# inherit the display manager service's.
#
# Rendering is untouched. The compositor keeps presenting through its existing
# GLES/GBM path; this only decides which card's KMS planes it commits to.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.desktop;
in
{
  options.losos.desktop.drmDevice = lib.mkOption {
    type = lib.types.nullOr lib.types.str;
    default = null;
    example = "/dev/dri/card1";
    description = ''
      DRM card node for derisk's compositor to scan out on, for example
      /dev/dri/card1. Null chooses the connected card with the best device at
      every greeter and session start; a card handed to a VM or one with no
      display plugged in is skipped. When no card has a display, mcsapi's own
      selection runs instead.
    '';
  };

  config = {
    systemd.services.losos-kms = {
      description = "Choose the DRM/KMS device for derisk's compositor";
      wantedBy = [ "graphical.target" ];
      before = [ "derisk-display-manager.service" ];
      after = [
        "systemd-udev-trigger.service"
        "losos-hardware-fallback.service"
      ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        RuntimeDirectory = "losos/kms";
        ExecStart = lib.escapeShellArgs (
          [
            (lib.getExe pkgs.losos-kms)
            "select"
          ]
          ++ lib.optional (cfg.drmDevice != null) [
            "--device"
            cfg.drmDevice
          ]
        );
      };
    };

    # A monitor plugged into another card, or a card appearing after boot,
    # changes the answer. mcsapi follows connectors on the card it already
    # opened; this re-runs the card choice for the next greeter or session.
    services.udev.extraRules = ''
      SUBSYSTEM=="drm", ACTION=="add|change|remove", TAG+="systemd", ENV{SYSTEMD_WANTS}+="losos-kms.service"
    '';
  };
}
