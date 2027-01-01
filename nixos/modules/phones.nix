# Phones with KDE Connect or LosOS Connect (docs/phones.md): derisk-connect, a
# service of the person's session, connects to the ones paired on Settings'
# Phones page. Until that page turns it on, it only waits.
#
# It calls the phones and never the other way round, so the firewall has no
# port to open. The phones are found over mDNS by resolved (network.nix).
{ config, pkgs, ... }:

{
  systemd.packages = [ pkgs.derisk.connect ];
  systemd.user.services.derisk-connect = {
    # The unit's [Install] section means nothing to NixOS.
    wantedBy = [ "graphical-session.target" ];
    # flatpak and losos-schizo, which say what the phone is shown.
    path = [ config.system.path ];
    # For its socket. derisk's others are there too, so the folder stays.
    serviceConfig = {
      RuntimeDirectory = "derisk";
      RuntimeDirectoryMode = "0700";
      RuntimeDirectoryPreserve = true;
    };
  };
}
