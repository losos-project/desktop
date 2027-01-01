# The icon in the top bar while schizo mode is on (schizo.nix).
# losos-schizo-progress runs exactly that long, and its status is how far Tor
# is: `Connecting to Tor (45% complete).`, `Connected to Tor.`, or
# `Not connected:` and why.
{
  imports = [ ./indicators.nix ];

  losos.indicators.schizo = {
    units = [ "losos-schizo-progress.service" ];
    states = [
      {
        status = "Connecting to Tor";
        label = "Schizo mode: connecting to Tor";
        svg = ./indicators/schizo-connecting.svg;
      }
      {
        status = "Connected to Tor";
        label = "Schizo mode: connected to Tor";
        svg = ./indicators/schizo-connected.svg;
      }
      {
        status = "Not connected";
        svg = ./indicators/schizo-not-connected.svg;
      }
    ];
    opens = {
      app = "org.derisk.settings";
      action = "network";
    };
  };
}
