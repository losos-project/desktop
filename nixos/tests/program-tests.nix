# The checks that need no VM of the image: the system builds, each program
# passes its own tests, and the source keeps to its rules. For ./default.nix.
{
  self,
  pkgs,
  common,
}:

let
  inherit (pkgs) lib;
  inherit (pkgs.stdenv.hostPlatform) system;
in
{
  # Building the toplevel evaluates every module and every assertion in
  # them, which is most of what can go wrong in a configuration.
  toplevel = self.packages.${system}.toplevel;
}
# Each program's own test suite runs as part of its build.
// lib.genAttrs [
  "losos-installer"
  "losos-report"
  "losos-hardware"
  "losos-home-disks"
  "losos-peripherals"
  "losos-gaming"
  "losos-focus"
  "losos-notch"
  "losos-derisk"
  "losos-power"
  "losos-security"
  "losos-swap"
  "losos-windows-installer"
  "derisk"
  "losos-adblock"
  "losos-backup"
  "losos-boxes"
  "losos-catalogues"
  "losos-machine-labels"
  "losos-packages"
  "losos-router"
  "losos-terminal"
  "losos-login-bridge"
  "losos-tokens"
] (name: self.legacyPackages.${system}.${name})
// {
  # Every script has a font, each language its own shapes (fonts.nix).
  fonts = import ./fonts.nix { inherit pkgs; };
  # Another name, logo, accent and wallpaper take LosOS Desktop's place.
  branding = import ./branding.nix { inherit pkgs common; };
  # Every code rule, the ones of LosOS, old findings aside (AGENTS.md).
  code-rules = import ../../nix/code-rules.nix {
    inherit pkgs;
    src = self;
    lososRules = common.packages.${system}.cargo-losos-rules;
  };
  # What a setuid program is not told by whoever starts it.
  setuid-environment = import ./setuid-environment.nix {
    inherit pkgs;
    inherit (self.nixosConfigurations.losos-desktop-x86_64) config;
  };
  # A change to one Rust program rebuilds that program alone.
  workspace-source = import ./workspace-source.nix {
    inherit pkgs;
    inherit (self.legacyPackages.${system}) losos-workspace;
  };
  # Fake-sysfs tests for the compositor's DRM/KMS device choice; no GPU.
  losos-kms = self.legacyPackages.${system}.losos-kms.tests.select;
  # When a missing login screen counts against an update (login-health.nix).
  losos-login-health = (pkgs.callPackage ../pkgs/losos-login-health.nix { }).tests.verdicts;
  # A Limine menu rewrite that would leave zero boot entries fails this check instead of shipping "config file contains no valid entries".
  limine-menu = import ./limine-menu.nix { inherit pkgs; };
  # The Danube machine's guest agent starts only after losos-guest-run is in
  # place (danube-machine-cd.nix).
  danube-machine-cd = import ./danube-machine-cd.nix { inherit pkgs; };
  # A release the release key did not sign never reaches sysupdate.
  update-source = import ./update-source.nix { inherit pkgs; };
  # Nor does one that GitHub has not attested.
  update-attested = import ./update-attested.nix {
    inherit pkgs;
    inherit (self.legacyPackages.${system}) losos-attestation-check;
  };
  # A machine that newer releases are kept from says so (update-confirmed.nix).
  update-confirmed = import ./update-confirmed.nix { inherit pkgs; };
  # LosOS's layout and updates (storage.nix, rebuild.nix), switched on.
  storage = import ./storage.nix { inherit pkgs common self; };
}
