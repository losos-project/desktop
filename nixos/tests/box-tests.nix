# The VM tests of the desktop beside a LosOS box, for ./default.nix.
{ pkgs }:

let
  run = pkgs.testers.runNixOSTest;
in
{
  # LosOS boxes, one announcing _losos._tcp and one from before
  # that, found over mDNS and offered as applications (losos-boxes.nix).
  losos-boxes = run ./losos-boxes.nix;
  # A real LosOS box, from the commit the losos client is pinned to,
  # beside the desktop: found by its announcement, signed in to with
  # losos, and backed up to (losos-box.nix).
  losos-box = import ./losos-box.nix { inherit pkgs; };
  # A person's backups reach a Nextcloud and a Forgejo laid out as a
  # LosOS box lays them out, files to one and a repository to the
  # other, then again after changes (backup.nix).
  backup = run ./backup.nix;
  # Company accounts: a computer joined to a LosOS box's LosOS Login
  # (Authelia), the first login making each person's homed record,
  # refusals, the offline fallback to homed and a password changed
  # at the box (company.nix).
  company = run ./company.nix;
}
