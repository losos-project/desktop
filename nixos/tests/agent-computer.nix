# The computer agent-machine.nix opens the Agent on: a person, someone else,
# and the two listeners that stand in for the desktop's half.
{ pkgs, ... }:
{
  imports = [
    ./emulated-guests.nix
    ../modules/machine-networks.nix
    ../modules/machine-keeper.nix
    ../modules/machine-windows.nix
    ../modules/agent.nix
  ];
  nixpkgs.overlays = [
    (import ../pkgs)
    # The image's derisk (allocator.nix), which the cache has: any other
    # is built here first, 38 minutes on CI.
    (_: prev: { derisk = prev.derisk.override { withHardenedMalloc = true; }; })
  ];

  virtualisation = {
    cores = 4;
    memorySize = 4096;
  };

  # A person, signed in as far as the machine's unit cares: their own
  # systemd runs, which is what it binds itself to.
  users.users.alex = {
    isNormalUser = true;
    uid = 1000;
    linger = true;
  };
  # Someone else on the same computer.
  users.users.sam = {
    isNormalUser = true;
    uid = 1001;
  };

  environment.etc."vsock-listen.py".source = ./vsock-listen.py;
  environment.etc."window-listen.py".source = ./window-listen.py;

  environment.systemPackages = [
    pkgs.python3
    pkgs.jq
    pkgs.qemu-utils
  ];
}
