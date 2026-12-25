# The ad blocker's services (adblock.nix, adblock-forwarder.nix) run as the
# same user with the same confinement: a reader and writer of its own state
# and a sender of DNS and HTTPS, with no capabilities (systemd binds port 53
# for the forwarder).
{
  User = "losos-adblock";
  Group = "losos-adblock";
  CapabilityBoundingSet = "";
  NoNewPrivileges = true;
  ProtectSystem = "strict";
  ProtectHome = true;
  PrivateTmp = true;
  PrivateDevices = true;
  ProtectKernelTunables = true;
  ProtectKernelModules = true;
  ProtectControlGroups = true;
  RestrictAddressFamilies = [
    "AF_INET"
    "AF_INET6"
    "AF_UNIX"
  ];
  RestrictNamespaces = true;
  LockPersonality = true;
  SystemCallArchitectures = "native";
  SystemCallFilter = [ "@system-service" ];
}
