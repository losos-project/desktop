# An update whose login screen never appears is not marked good, so once its
# tries are spent the PC starts the version before it (docs/boot-loaders.md,
# "Boot counting").
#
# systemd-boot-check-no-failures (boot.nix) cannot see that. The display
# manager says it is ready before its first login screen and starts another
# when one dies, so its unit is active whether or not anything is on the
# screen. Having it wait for the login screen instead would be worse: a PC
# with no monitor would never be ready, systemd would stop and restart the
# display manager every 90 seconds, and a unit that is restarting is not a
# failed one, so the check would still pass.
#
# So this asks what the display manager has on the screen, after everything
# else is up and with nothing but boot-complete.target waiting. What it takes
# for a verdict is in src/losos-login-health: in short, a PC with no display,
# or that never showed a login screen, passes.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # Fails where the image's derisk runs already. The login screen that hangs
  # has to go first, as it keeps the display.
  useImagesDerisk = pkgs.writeShellApplication {
    name = "losos-use-images-derisk";
    runtimeInputs = [
      config.systemd.package
      pkgs.losos-derisk
    ];
    text = ''
      [ -s /run/losos-derisk/version ] || exit 1
      losos-derisk failed
      systemctl stop derisk-display-manager.service
      loginctl terminate-user derisk-greeter || true
      systemctl start derisk-display-manager.service
    '';
  };
in
{
  systemd.services.losos-login-health = {
    description = "Check that the login screen appeared";
    # As systemd-boot-check-no-failures is wired. First-boot setup holds
    # graphical.target up for as long as the person takes, so none of that
    # counts here.
    requiredBy = [ "boot-complete.target" ];
    before = [ "boot-complete.target" ];
    after = [
      "graphical.target"
      "derisk-display-manager.service"
    ];
    # A rebuild on LosOS's layout must not judge the system that is running.
    restartIfChanged = false;
    environment.LOSOS_LOGIN_HEALTH_FALLBACK = lib.getExe useImagesDerisk;
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      # The program has a limit of its own.
      TimeoutStartSec = "infinity";
      # Whether any version has shown a login screen on this PC. On the root
      # partition, which every version shares.
      StateDirectory = "losos-login-health";
      ExecStart = lib.getExe (pkgs.callPackage ../pkgs/losos-login-health.nix { });
    };
  };
}
