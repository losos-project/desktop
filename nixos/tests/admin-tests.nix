# The VM tests of what an administrator does without a root shell, and of what
# guards the network, for ./default.nix.
{ pkgs, common }:

let
  run = import ./run.nix { inherit pkgs common; };
  # For a test that has the mDNS options itself, or no use for them.
  runPlain =
    test:
    pkgs.testers.runNixOSTest {
      imports = [ test ];
      defaults.imports = [ ./image-kernel.nix ];
    };
in
{
  # losos-shares starts the shares machine and keeps a share's password.
  shares-add = runPlain (import ./shares-add.nix { inherit common; });
  # losos-adblock takes lists, exceptions and DNS servers of one's own.
  adblock-own = runPlain ./adblock-own.nix;
  # Schizo mode's reboot waits for root's shutdown locks, and no one else's.
  schizo-reboot = runPlain ./schizo-reboot.nix;
  # A failed download of the eID klient is not recorded as done.
  eid-fetch = import ./eid-fetch.nix { inherit pkgs; };
  # The VPN's units start every time (vpn.nix).
  vpn = run ./vpn.nix;
  # sys-net stays in schizo mode whatever else stops (schizo-hold.nix).
  schizo-hold = run ./schizo-hold.nix;
  # Tor leaves by a card the host had to keep, and nothing else does
  # (schizo-kill-switch.nix).
  schizo-kept-card = run ./schizo-kept-card.nix;
  # Nothing goes around the VPN or an edge (losos-netd's guard.rs).
  tunnel-guard = run ./tunnel-guard.nix;
  # losos-account adds and changes accounts, for an administrator alone.
  accounts = runPlain ./accounts.nix;
  # losos-system update waits for the update and fails when it does.
  update = runPlain (import ./update.nix { inherit common; });
}
