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
# This only decides which card's KMS planes the compositor commits to. What
# draws the frame is mcsapi's choice (docs/rendering.md): the processor, with
# Mesa's llvmpipe, unless `losos.desktop.gpuRendering` asks for the card.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.desktop;

  # derisk with the card losos-kms picked. derisk starts the greeter and each
  # session through PAM, whose environment is built from pam's own list, not
  # from the display manager's, so both exec this. The file only assigns, so
  # the card has to be exported for derisk to see it. It was picked at boot:
  # a card that has since lost its display, or gone to a VM, is left out and
  # mcsapi selects, as it does when the file is absent.
  deriskCommand = pkgs.writeShellScript "derisk-with-kms" ''
    if [ -r /run/losos/kms/device.env ]; then
      . /run/losos/kms/device.env
      card=$(${pkgs.coreutils}/bin/readlink -f "$MCSAPI_DRM_DEVICE")
      if ${pkgs.gnugrep}/bin/grep -qsx connected "/sys/class/drm/''${card##*/}"-*/status; then
        export MCSAPI_DRM_DEVICE
      else
        unset MCSAPI_DRM_DEVICE
      fi
    fi
    # Present only when losos.desktop.gpuRendering asks for the card.
    [ ! -r /etc/losos/renderer.env ] || . /etc/losos/renderer.env
    exec "${lib.getExe pkgs.derisk}" "$@"
  '';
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

  options.losos.desktop.gpuRendering = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = ''
      Draw the desktop, the login screen included, with the graphics card
      instead of the processor. By default derisk's compositor draws with
      Mesa's llvmpipe and the card only scans the frame out, which leaves its
      3D engine free for virtual machines and games. A person can ask for the
      card for their own session in Settings > Power.
    '';
  };

  options.losos.desktop.deriskCommand = lib.mkOption {
    type = lib.types.path;
    internal = true;
    readOnly = true;
    default = deriskCommand;
    description = "derisk, told which card to scan out on.";
  };

  config = {
    # The wrapper that starts the greeter and each session sources this
    # (display-manager.nix), as it does the card losos-kms picked.
    environment.etc."losos/renderer.env" = lib.mkIf cfg.gpuRendering {
      text = "export MCSAPI_RENDERER=gpu\n";
    };

    systemd.services.losos-kms = {
      description = "Choose the DRM/KMS device for derisk's compositor";
      wantedBy = [ "graphical.target" ];
      before = [
        "derisk-setup.service"
        "derisk-display-manager.service"
      ];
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
          ++ lib.optionals (cfg.drmDevice != null) [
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
