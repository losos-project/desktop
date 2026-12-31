# Windows app support, macOS' and iOS', for flake.nix's checks: their containers
# and questions, and downloads, setups and a Windows that outlast what cuts
# them off. The scripts' own tests need no VM.
{ pkgs, common }:

let
  run = import ./run.nix { inherit pkgs common; };
in
{
  windows-apps = run ./windows-apps.nix;
  macos-apps = run ./macos-apps.nix;
  apple-systems = run ./apple-systems.nix;
  container-download = run ./container-download.nix;
  guest-sleep = run ./guest-sleep.nix;
  app-support-lifetime = run ./app-support-lifetime.nix;
  android-frozen = run ./android-frozen.nix;
  app-support-screen = run ./app-support-screen.nix;
  windows-keep = import ./windows-keep.nix { inherit pkgs; };
  windows-card = import ./windows-card.nix { inherit pkgs; };
  windows-guest-install = import ./windows-guest-install.nix { inherit pkgs; };
  macos-card = import ./macos-card.nix { inherit pkgs; };
  macos-shared-folder = import ./macos-shared-folder.nix { inherit pkgs; };
  linux-systems = import ./linux-systems.nix { inherit pkgs; };
  puredarwin-network = import ./puredarwin-network.nix { inherit pkgs; };
  puredarwin-predeploy = import ./puredarwin-predeploy.nix { inherit pkgs; };
  guest-dns = import ./guest-dns.nix { inherit pkgs; };
}
