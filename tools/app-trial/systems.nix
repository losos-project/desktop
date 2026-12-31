# What app-trial opens Ubuntu's and Fedora's apps with
# (docs/linux-app-trial.md): the image's app support with its units, and a
# small desktop.
#
#   nix build --impure --expr \
#     'import ./tools/app-trial/systems.nix (builtins.getFlake (toString ./.))'
flake:
let
  pkgs = flake.legacyPackages.x86_64-linux;
  inherit (flake.nixosConfigurations.losos-desktop-x86_64.config.systemd.user) units;
  desktop = import ./desktop.nix pkgs;
  unit = name: {
    name = "units/${name}";
    value = "${units.${name}.unit}/${name}";
  };
in
pkgs.linkFarm "app-trial-systems-kit" (
  {
    inherit (desktop) bin share "dbus-1/session.conf";
    systems = pkgs.linux-systems;
    openssh = pkgs.openssh;
  }
  // builtins.listToAttrs (
    map unit [
      "linux-system-setup@.service"
      "linux-system@.service"
    ]
  )
)
