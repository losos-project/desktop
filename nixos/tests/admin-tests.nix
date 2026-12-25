# The VM tests of what an administrator does without a root shell, and of what
# guards the network, for ./default.nix.
{ pkgs, common }:

{
  # losos-shares starts the shares machine and keeps a share's password.
  shares-add = pkgs.testers.runNixOSTest (import ./shares-add.nix { inherit common; });
  # losos-adblock takes lists, exceptions and DNS servers of one's own.
  adblock-own = pkgs.testers.runNixOSTest ./adblock-own.nix;
  # Schizo mode's reboot waits for root's shutdown locks, and no one else's.
  schizo-reboot = pkgs.testers.runNixOSTest ./schizo-reboot.nix;
  # A failed download of the eID klient is not recorded as done.
  eid-fetch = import ./eid-fetch.nix { inherit pkgs; };
  # The VPN's units start every time (vpn.nix).
  vpn = pkgs.testers.runNixOSTest ./vpn.nix;
  # sys-net stays in schizo mode whatever else stops (schizo-hold.nix).
  schizo-hold = pkgs.testers.runNixOSTest ./schizo-hold.nix;
  # Nothing goes around the VPN or an edge (losos-netd's guard.rs).
  tunnel-guard = pkgs.testers.runNixOSTest ./tunnel-guard.nix;
  # losos-account adds and changes accounts, for an administrator alone.
  accounts = pkgs.testers.runNixOSTest ./accounts.nix;
  # losos-system update waits for the update and fails when it does.
  update = pkgs.testers.runNixOSTest (import ./update.nix { inherit common; });
}
