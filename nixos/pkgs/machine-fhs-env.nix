# buildFHSEnv for a machine's programs (guest/eid.nix, guest/games.nix), with
# the languages that the machine itself has. nixpkgs puts in every language of
# the C library, 230 MB of which only the machine's own is ever asked for.
{ pkgs, glibcLocales }:

let
  some = pkgs // {
    inherit glibcLocales;
  };
in
pkgs.buildFHSEnv.override {
  callPackage = path: args: pkgs.callPackage path (args // { pkgs = some; });
}
