# The printer of ../printers.nix: an IPP Everywhere printer that announces
# itself with Avahi, and a CUPS with the queue `printer` for it, as a USB
# printer's machine has one (../../guest/printer.nix).
{ config, pkgs, ... }:

{
  networking.firewall.enable = false;
  services.avahi = {
    enable = true;
    publish.enable = true;
    publish.userServices = true;
  };
  services.printing = {
    enable = true;
    startWhenNeeded = false;
    extraConf = "ServerAlias *";
  };
  # In place of the machine's vsock port: CUPS's socket, as local to it.
  systemd.services.forward = {
    wantedBy = [ "multi-user.target" ];
    after = [ "cups.service" ];
    serviceConfig.ExecStart = "${pkgs.socat}/bin/socat TCP-LISTEN:3245,fork,reuseaddr UNIX-CONNECT:/run/cups/cups.sock";
  };
  # ippeveprinter listens on both addresses of its name, or not at all.
  networking.hosts = {
    ${config.networking.primaryIPAddress} = [ "office.local" ];
    ${config.networking.primaryIPv6Address} = [ "office.local" ];
  };
  systemd.services.office = {
    wantedBy = [ "multi-user.target" ];
    wants = [ "network-online.target" ];
    after = [
      "avahi-daemon.service"
      "network-online.target"
    ];
    startLimitIntervalSec = 0;
    serviceConfig = {
      StateDirectory = "office";
      ExecStart = "${pkgs.cups}/bin/ippeveprinter -2 -k -p 8631 -n office.local -d /var/lib/office -f application/pdf,image/pwg-raster,image/urf Office";
      Restart = "on-failure";
      RestartSec = 1;
    };
  };
  systemd.services.machine-queue = {
    wantedBy = [ "multi-user.target" ];
    after = [
      "office.service"
      "cups.service"
    ];
    path = [ pkgs.cups ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = ''
      until lpadmin -p printer -D "LosOS Test Printer (USB)" -E \
        -v ipp://office.local:8631/ipp/print -m everywhere; do
        sleep 1
      done
    '';
  };
}
