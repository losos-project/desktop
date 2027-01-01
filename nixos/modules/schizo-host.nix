# What the host's half of schizo mode (schizo.nix) shares between its files:
# the choice, what every unit has in common, who routes, and the routing.
{ config }:

rec {
  flag = "/var/lib/losos/schizo";
  # The gateway machine.
  name = "losos-tor-gateway";
  # What the gateway's Tor last said of itself, and `tor=connected` once names
  # go through it (schizo-progress.nix).
  progress = "/run/losos-schizo-progress/status";

  # Every unit of schizo mode runs only while it is on, is stopped with the
  # target, and starts again with it.
  partOf = {
    unitConfig.ConditionPathExists = flag;
    partOf = [ "losos-schizo.target" ];
    wantedBy = [ "losos-schizo.target" ];
  };

  # The routing table the host's and its machines' connections take while
  # schizo mode is on, and the mark its machines' packets carry to reach it.
  table = "152";
  mark = "0x1520";

  # With the network machine (Matus's network VM, which holds the PC's
  # network cards and routes for the host and every machine), that machine
  # is the gateway's router on its uplink and the host's way to it on the
  # inside network, and it does the routing, the DNS and its own cards' MAC
  # addresses itself when schizo mode starts. Without it, the host does all
  # of it.
  standalone = !(config.losos.machines.network.enable or false);
}
