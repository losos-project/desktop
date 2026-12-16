# Updates as LosOS makes them, with LosOS's layout (losos.storage.stateless):
# the machine keeps a clone of this flake in /etc/nixos and rebuilds itself
# from it with nixos-rebuild, through losos-project/common's updates module.
#
# The rebuild is impure so the flake can read /etc/nixos/install-target.nix
# (install-target.nix), which the installer writes and which is not in the
# clone's tree: without it a rebuild would forget the machine's drives,
# firmware and unlock mode.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos.storage;
  # The flake's configuration for this machine, losos-desktop-<arch>.
  arch = pkgs.stdenv.hostPlatform.parsed.cpu.name;
in
{
  config = lib.mkIf cfg.stateless {
    nix.enable = true;
    system.switch.enable = true;
    nix.settings.experimental-features = [
      "nix-command"
      "flakes"
    ];

    losos.common.updates = {
      enable = true;
      flake = "git+file:///etc/nixos#losos-desktop-${arch}";
      # A desktop restarts when its person does; a new kernel waits for it.
      allowReboot = false;
    };
  };
}
