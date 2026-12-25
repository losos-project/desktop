# The VM tests of what an administrator does without a root shell, and of what
# guards the network, for ./default.nix.
{ pkgs, common }:

{
  # losos-shares starts the shares machine and keeps a share's password.
  shares-add = pkgs.testers.runNixOSTest (import ./shares-add.nix { inherit common; });
}
