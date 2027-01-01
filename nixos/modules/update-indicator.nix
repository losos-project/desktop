# The icon in the top bar while a system update downloads (update.nix).
{
  imports = [ ./indicators.nix ];

  # sysupdate says how far it is, and systemd listens only if told to.
  systemd.services.systemd-sysupdate-update.serviceConfig.NotifyAccess = "main";

  losos.indicators.system-update = {
    units = [ "systemd-sysupdate-update.service" ];
    states = [
      {
        status = "Updating";
        label = "Downloading a system update";
        svg = ./indicators/system-update.svg;
      }
    ];
    opens = {
      app = "org.derisk.settings";
      action = "system";
    };
  };
}
