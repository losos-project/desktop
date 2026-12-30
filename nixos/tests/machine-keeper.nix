# The machines' keeper (nixos/modules/machine-keeper.nix): what an
# administrator's programs may do without a password, what they may not, and
# that a machine it starts is confined as docs/hypervisor.md says.
#
#  - alice, an administrator, makes, starts and stops machines. A host disk, a
#    file, a folder or a device in one of them is refused without a password,
#    and given with it. bob may do none of it.
#  - QEMU is an account of the machine's own, which can open neither the
#    machine's disk nor any device but its own.
#  - A machine libvirt kept comes along, with the disk under its disk, its
#    firmware's variables and its TPM.
#  - What ran when the computer was turned off runs again.
#
# The machines have nothing to boot: machines.nix asks that of a real one.
{
  name = "losos-desktop-machine-keeper";

  node.pkgsReadOnly = false;

  nodes.host =
    { lib, pkgs, ... }:
    {
      imports = [
        ./emulated-guests.nix
        ../modules/network.nix
        ../modules/adblock.nix
        ../modules/libvirt.nix
        ../modules/machine-labels.nix
        ../modules/machine-keeper.nix
      ];
      nixpkgs.overlays = [
        # Without its patched GTK and Qt, as service-machines.nix has it.
        (
          final: prev:
          removeAttrs (import ../pkgs final prev) [
            "gtk3"
            "gtk4"
            "qt5"
            "qt6"
          ]
        )
      ];
      security.polkit.enable = true;
      users.users = {
        alice = {
          isNormalUser = true;
          password = "alices";
          extraGroups = [ "wheel" ];
        };
        bob.isNormalUser = true;
      };
      environment.systemPackages = [
        pkgs.losos-machine-keeper
        pkgs.python3
        pkgs.qemu-utils
        pkgs.nftables
      ];
      environment.etc = {
        "machines/small.xml".source = ./machine-keeper/small.xml;
        "machines/libvirts.xml".source = ./machine-keeper/libvirts.xml;
        "machines/with-password.py".source = ./machine-keeper/with-password.py;
      };
      # Nothing in them listens to a power button.
      systemd.services."losos-machine@".serviceConfig.TimeoutStopSec = lib.mkForce 20;
      virtualisation = {
        memorySize = 2048;
        emptyDiskImages = [ 64 ];
      };
    };

  testScript = builtins.readFile ./machine-keeper/test.py;
}
